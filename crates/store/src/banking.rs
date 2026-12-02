//! Banking: bank book with reconciliation, statement matching, cheque register, period lock.
use crate::{check_date, invalid, Company, Perm, Result};
use serde::{Deserialize, Serialize};
use techomato_engine::money::parse_amount;

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct BankRow {
    pub voucher_id: i64,
    pub date: String,
    pub voucher_type: String,
    pub number: String,
    pub particulars: String,
    /// Signed paise on this bank ledger: + deposit (Dr), - payment (Cr).
    pub amount: i64,
    pub bank_date: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BankBook {
    pub rows: Vec<BankRow>,
    pub balance_books: i64,
    /// Deposits in books not yet in the bank.
    pub uncleared_deposits: i64,
    /// Payments in books not yet presented (positive number).
    pub uncleared_payments: i64,
    pub balance_bank: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct StatementLine {
    pub date: String,
    pub description: String,
    /// Signed like the books: + deposit, - withdrawal.
    pub amount: i64,
}

#[derive(Debug, Serialize)]
pub struct StatementMatch {
    pub line: StatementLine,
    pub voucher_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct BankInstrument {
    pub voucher_id: i64,
    pub date: String,
    pub number: String,
    pub voucher_type: String,
    pub txn_type: String,
    pub inst_no: String,
    pub inst_date: Option<String>,
    pub bank_name: String,
    pub post_dated: bool,
    pub amount: i64,
    pub particulars: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Cheque {
    pub id: Option<i64>,
    pub ledger_id: i64,
    pub kind: String,
    pub number: String,
    pub date: String,
    pub amount: i64,
    #[serde(default)]
    pub party: String,
    #[serde(default = "pending")]
    pub status: String,
    #[serde(default)]
    pub voucher_id: Option<i64>,
}
fn pending() -> String {
    "Pending".into()
}

fn split_csv(line: &str) -> Vec<String> {
    let (mut out, mut cur, mut q) = (vec![], String::new(), false);
    let mut it = line.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if q && it.peek() == Some(&'"') => {
                cur.push('"');
                it.next();
            }
            '"' => q = !q,
            ',' if !q => out.push(std::mem::take(&mut cur).trim().to_string()),
            _ => cur.push(c),
        }
    }
    out.push(cur.trim().to_string());
    out
}

fn parse_date(s: &str) -> Option<String> {
    let s = s.trim();
    [
        "%Y-%m-%d", "%d/%m/%Y", "%d-%m-%Y", "%d-%b-%Y", "%d/%m/%y", "%d %b %Y",
    ]
    .iter()
    .find_map(|f| chrono::NaiveDate::parse_from_str(s, f).ok())
    .map(|d| d.format("%Y-%m-%d").to_string())
}

/// Parse a bank statement CSV. Needs a header row with a date column plus either
/// debit+credit (withdrawal/deposit) columns or one signed amount column.
pub fn parse_statement(csv: &str) -> Result<Vec<StatementLine>> {
    let mut lines = csv
        .trim_start_matches('\u{feff}')
        .lines()
        .filter(|l| !l.trim().is_empty());
    let Some(head) = lines.next() else {
        return invalid("The statement file is empty");
    };
    let h: Vec<String> = split_csv(head).iter().map(|c| c.to_lowercase()).collect();
    let find = |keys: &[&str]| h.iter().position(|c| keys.iter().any(|k| c.contains(k)));
    let (Some(d), desc) = (
        find(&["date"]),
        find(&["narration", "description", "particulars", "remarks"]),
    ) else {
        return invalid("No Date column found in the statement header");
    };
    let dr = find(&["debit", "withdrawal"]);
    let cr = find(&["credit", "deposit"]);
    let amt = find(&["amount"]);
    if (dr.is_none() || cr.is_none()) && amt.is_none() {
        return invalid(
            "Need Debit and Credit (or Withdrawal and Deposit) columns, or an Amount column",
        );
    }
    let mut out = vec![];
    for (n, l) in lines.enumerate() {
        let f = split_csv(l);
        let cell = |i: Option<usize>| i.and_then(|i| f.get(i)).map(String::as_str).unwrap_or("");
        let Some(date) = parse_date(cell(Some(d))) else {
            continue; // opening/closing balance rows and footers
        };
        let p = |s: &str| parse_amount(s).or_else(|e| invalid(format!("Row {}: {e}", n + 2)));
        let amount = match (dr, cr) {
            (Some(dr), Some(cr)) => p(cell(Some(cr)))? - p(cell(Some(dr)))?,
            _ => p(cell(amt))?,
        };
        if amount != 0 {
            out.push(StatementLine {
                date,
                description: cell(desc).to_string(),
                amount,
            });
        }
    }
    Ok(out)
}

impl Company {
    pub async fn bank_ledgers(&self) -> Result<Vec<(i64, String)>> {
        self.require_login()?;
        Ok(sqlx::query_as(
            "WITH RECURSIVE b(id) AS (SELECT id FROM account_groups WHERE name IN ('Bank Accounts','Bank OD A/c')
               UNION SELECT g.id FROM account_groups g JOIN b ON g.parent_id=b.id)
             SELECT id, name FROM ledgers WHERE group_id IN (SELECT id FROM b) ORDER BY name",
        )
        .fetch_all(&self.pool)
        .await?)
    }

    /// Bank book up to `to`, with the reconciliation statement as at that date.
    pub async fn bank_book(&self, ledger_id: i64, from: &str, to: &str) -> Result<BankBook> {
        self.require(Perm::Reports)?;
        crate::reports::check_period(from, to)?;
        let rows: Vec<BankRow> = sqlx::query_as(
            "SELECT v.id AS voucher_id, v.date, t.name AS voucher_type, v.number,
               COALESCE((SELECT l.name FROM journal_lines j2 JOIN ledgers l ON l.id=j2.ledger_id
                         WHERE j2.voucher_id=v.id AND j2.ledger_id<>?1 ORDER BY j2.line_no LIMIT 1),'') AS particulars,
               SUM(j.amount) AS amount, r.bank_date
             FROM journal_lines j JOIN vouchers v ON v.id=j.voucher_id
             JOIN voucher_types t ON t.id=v.voucher_type_id
             LEFT JOIN bank_recon r ON r.voucher_id=v.id AND r.ledger_id=?1
             WHERE j.ledger_id=?1 AND v.cancelled=0 AND v.in_books=1 AND v.date BETWEEN ?2 AND ?3
             GROUP BY v.id ORDER BY v.date, v.id",
        )
        .bind(ledger_id).bind(from).bind(to)
        .fetch_all(&self.pool).await?;
        let opening: i64 = sqlx::query_scalar(
            "SELECT l.opening + COALESCE((SELECT SUM(j.amount) FROM journal_lines j JOIN vouchers v ON v.id=j.voucher_id
                WHERE j.ledger_id=l.id AND v.cancelled=0 AND v.in_books=1 AND v.date < ?2),0) FROM ledgers l WHERE l.id=?1",
        )
        .bind(ledger_id).bind(from)
        .fetch_one(&self.pool).await?;
        let balance_books = opening + rows.iter().map(|r| r.amount).sum::<i64>();
        // Cleared only counts if the bank date falls on or before the statement date.
        let open = |r: &&BankRow| r.bank_date.as_deref().is_none_or(|b| b > to);
        let uncleared_deposits = rows
            .iter()
            .filter(open)
            .filter(|r| r.amount > 0)
            .map(|r| r.amount)
            .sum();
        let uncleared_payments = rows
            .iter()
            .filter(open)
            .filter(|r| r.amount < 0)
            .map(|r| -r.amount)
            .sum();
        Ok(BankBook {
            balance_bank: balance_books - uncleared_deposits + uncleared_payments,
            rows,
            balance_books,
            uncleared_deposits,
            uncleared_payments,
        })
    }

    /// Mark a bank-ledger entry as cleared on `bank_date`, or clear the mark with `None`.
    pub async fn set_bank_date(
        &self,
        voucher_id: i64,
        ledger_id: i64,
        bank_date: Option<String>,
    ) -> Result<()> {
        self.require(Perm::VoucherCreate)?;
        if !self.bank_ledgers().await?.iter().any(|b| b.0 == ledger_id) {
            return invalid("Only bank ledgers can be reconciled");
        }
        let on_ledger: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM journal_lines WHERE voucher_id=? AND ledger_id=?",
        )
        .bind(voucher_id)
        .bind(ledger_id)
        .fetch_one(&self.pool)
        .await?;
        if on_ledger == 0 {
            return invalid("That voucher has no entry on this bank ledger");
        }
        match bank_date {
            Some(d) => {
                check_date(&d)?;
                sqlx::query("INSERT INTO bank_recon (voucher_id,ledger_id,bank_date) VALUES (?,?,?)
                             ON CONFLICT(voucher_id,ledger_id) DO UPDATE SET bank_date=excluded.bank_date")
                    .bind(voucher_id).bind(ledger_id).bind(d).execute(&self.pool).await?;
            }
            None => {
                sqlx::query("DELETE FROM bank_recon WHERE voucher_id=? AND ledger_id=?")
                    .bind(voucher_id)
                    .bind(ledger_id)
                    .execute(&self.pool)
                    .await?;
            }
        }
        self.audit(
            "reconcile",
            "voucher",
            Some(voucher_id),
            "bank date changed",
        )
        .await
    }

    /// Suggest matches between statement lines and unreconciled book entries: same amount,
    /// book date within `days` of the statement date, each entry used once, nearest date first.
    /// Nothing is written; the caller confirms with `set_bank_date`.
    pub async fn match_statement(
        &self,
        ledger_id: i64,
        lines: Vec<StatementLine>,
        days: i64,
    ) -> Result<Vec<StatementMatch>> {
        self.require(Perm::VoucherCreate)?;
        let (Some(lo), Some(hi)) = (
            lines.iter().map(|l| &l.date).min(),
            lines.iter().map(|l| &l.date).max(),
        ) else {
            return Ok(vec![]);
        };
        let pad = |d: &str, s: i64| {
            chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").map(|x| {
                (x + chrono::Duration::days(s))
                    .format("%Y-%m-%d")
                    .to_string()
            })
        };
        let (lo, hi) = (
            pad(lo, -days).unwrap_or_default(),
            pad(hi, days).unwrap_or_default(),
        );
        let mut book: Vec<(i64, String, i64)> = sqlx::query_as(
            "SELECT v.id, v.date, SUM(j.amount) FROM journal_lines j JOIN vouchers v ON v.id=j.voucher_id
             WHERE j.ledger_id=?1 AND v.cancelled=0 AND v.in_books=1 AND v.date BETWEEN ?2 AND ?3
               AND NOT EXISTS (SELECT 1 FROM bank_recon r WHERE r.voucher_id=v.id AND r.ledger_id=?1)
             GROUP BY v.id",
        )
        .bind(ledger_id).bind(&lo).bind(&hi).fetch_all(&self.pool).await?;
        let gap = |a: &str, b: &str| {
            let p = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
            (p(a) - p(b)).num_days().abs()
        };
        Ok(lines
            .into_iter()
            .map(|line| {
                let best = book
                    .iter()
                    .enumerate()
                    .filter(|(_, b)| b.2 == line.amount && gap(&b.1, &line.date) <= days)
                    .min_by_key(|(_, b)| gap(&b.1, &line.date))
                    .map(|(i, _)| i);
                let voucher_id = best.map(|i| book.remove(i).0);
                StatementMatch { line, voucher_id }
            })
            .collect())
    }

    /// Bank vouchers with their instrument details. `kind`: "post-dated" (flagged post-dated),
    /// "deposit" (receipts) or "payment" (payments), all within the dates given.
    pub async fn bank_instruments(&self, kind: &str, from: &str, to: &str) -> Result<Vec<BankInstrument>> {
        self.require(Perm::Reports)?;
        check_date(from)?;
        check_date(to)?;
        let filter = match kind {
            "post-dated" => "v.post_dated=1",
            "deposit" => "t.base_type='Receipt'",
            "payment" => "t.base_type='Payment'",
            _ => return invalid("Unknown instrument report"),
        };
        let sql = format!(
            "SELECT v.id AS voucher_id, v.date, v.number, t.name AS voucher_type, b.txn_type, b.inst_no, b.inst_date, b.bank_name, v.post_dated,
                    COALESCE((SELECT SUM(amount) FROM journal_lines WHERE voucher_id=v.id AND amount>0),0) AS amount,
                    COALESCE((SELECT l.name FROM journal_lines j JOIN ledgers l ON l.id=j.ledger_id WHERE j.voucher_id=v.id ORDER BY j.line_no LIMIT 1),'') AS particulars
             FROM vouchers v JOIN voucher_types t ON t.id=v.voucher_type_id JOIN voucher_bank b ON b.voucher_id=v.id
             WHERE v.cancelled=0 AND v.in_books=1 AND {filter} AND COALESCE(b.inst_date, v.date) BETWEEN ?1 AND ?2
             ORDER BY COALESCE(b.inst_date, v.date), v.id"
        );
        Ok(sqlx::query_as(&sql).bind(from).bind(to).fetch_all(&self.pool).await?)
    }

    pub async fn cheques(&self, ledger_id: i64) -> Result<Vec<Cheque>> {
        self.require(Perm::Reports)?;
        Ok(sqlx::query_as("SELECT id,ledger_id,kind,number,date,amount,party,status,voucher_id FROM cheques WHERE ledger_id=? ORDER BY date, number")
            .bind(ledger_id).fetch_all(&self.pool).await?)
    }

    pub async fn save_cheque(&self, c: Cheque) -> Result<i64> {
        self.require(Perm::VoucherCreate)?;
        check_date(&c.date)?;
        if c.amount <= 0 {
            return invalid("Cheque amount must be positive");
        }
        if !["Issued", "Received"].contains(&c.kind.as_str())
            || !["Pending", "Cleared", "Bounced", "Cancelled"].contains(&c.status.as_str())
        {
            return invalid("Unknown cheque kind or status");
        }
        let dup = |e: sqlx::Error| match &e {
            sqlx::Error::Database(d) if d.message().contains("UNIQUE") => crate::Error::Invalid(
                format!("Cheque {} is already registered for this bank", c.number),
            ),
            _ => e.into(),
        };
        let id = match c.id {
            Some(id) => {
                sqlx::query("UPDATE cheques SET kind=?,number=?,date=?,amount=?,party=?,status=?,voucher_id=? WHERE id=?")
                    .bind(&c.kind).bind(c.number.trim()).bind(&c.date).bind(c.amount).bind(&c.party).bind(&c.status).bind(c.voucher_id).bind(id)
                    .execute(&self.pool).await.map_err(dup)?;
                id
            }
            None => sqlx::query("INSERT INTO cheques (ledger_id,kind,number,date,amount,party,status,voucher_id) VALUES (?,?,?,?,?,?,?,?)")
                .bind(c.ledger_id).bind(&c.kind).bind(c.number.trim()).bind(&c.date).bind(c.amount).bind(&c.party).bind(&c.status).bind(c.voucher_id)
                .execute(&self.pool).await.map_err(dup)?.last_insert_rowid(),
        };
        self.audit(
            "save",
            "cheque",
            Some(id),
            &format!("{} {} {}", c.kind, c.number, c.status),
        )
        .await?;
        Ok(id)
    }

    pub async fn lock_date(&self) -> Result<Option<String>> {
        Ok(
            sqlx::query_scalar("SELECT lock_date FROM company WHERE id=1")
                .fetch_one(&self.pool)
                .await?,
        )
    }

    pub async fn set_lock_date(&self, d: Option<String>) -> Result<()> {
        self.require(Perm::ManageCompany)?;
        if let Some(d) = &d {
            check_date(d)?;
        }
        sqlx::query("UPDATE company SET lock_date=? WHERE id=1")
            .bind(&d)
            .execute(&self.pool)
            .await?;
        self.audit(
            "lock",
            "company",
            None,
            &format!("books locked up to {}", d.as_deref().unwrap_or("none")),
        )
        .await
    }

    /// Reject a change touching `date` when the books are locked through it.
    pub(crate) async fn check_unlocked(&self, date: &str) -> Result<()> {
        if let Some(l) = self.lock_date().await? {
            if date <= l.as_str() {
                return invalid(format!(
                    "Books are locked up to {l}; entries dated {date} cannot be changed"
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_debit_credit_statement() {
        let l = parse_statement("Date,Narration,Withdrawal,Deposit\n01/04/2024,\"CHQ 12, Rent\",\"1,000.50\",\n02-04-2024,NEFT,,2500\nTotal,,,\n").unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(
            (l[0].date.as_str(), l[0].amount, l[0].description.as_str()),
            ("2024-04-01", -100_050, "CHQ 12, Rent")
        );
        assert_eq!(l[1].amount, 250_000);
    }

    #[test]
    fn rejects_unknown_header() {
        assert!(parse_statement("Foo,Bar\n1,2").is_err());
    }
}
