//! Financial years: boundaries, the year-end checklist, closing and reopening.
//! Income and expense ledgers start every financial year at nil; their earlier results are
//! carried forward as "Profit & Loss A/c" (derived from the journal, never posted).
use crate::masters::descendants;
use crate::{invalid, Company, Perm, Result};
use chrono::{Datelike, NaiveDate};
use serde::Serialize;

fn parse(d: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(d, "%Y-%m-%d")
        .map_err(|_| crate::Error::Invalid(format!("'{d}' is not a valid date")))
}

fn start_in_year(fy_start: NaiveDate, year: i32) -> NaiveDate {
    // A 29 February year start falls back to 28 February in non-leap years.
    NaiveDate::from_ymd_opt(year, fy_start.month(), fy_start.day())
        .or_else(|| NaiveDate::from_ymd_opt(year, fy_start.month(), 28))
        .expect("valid month")
}

/// Start of the financial year containing `date`, for a company whose year begins on `fy_start`'s month/day.
pub fn fy_start_of(fy_start: &str, date: &str) -> Result<String> {
    let (fs, d) = (parse(fy_start)?, parse(date)?);
    let this = start_in_year(fs, d.year());
    let start = if d >= this {
        this
    } else {
        start_in_year(fs, d.year() - 1)
    };
    Ok(start.format("%Y-%m-%d").to_string())
}

/// Last day of the financial year that starts on `start`.
pub fn fy_end_of(fy_start: &str, start: &str) -> Result<String> {
    let (fs, s) = (parse(fy_start)?, parse(start)?);
    let next = start_in_year(fs, s.year() + 1);
    Ok((next - chrono::Duration::days(1))
        .format("%Y-%m-%d")
        .to_string())
}

#[derive(Debug, Serialize)]
pub struct FinancialYear {
    pub start: String,
    pub end: String,
    pub vouchers: i64,
    pub net_profit: i64,
    pub closed: bool,
    pub closed_by: String,
    pub closed_at: String,
}

impl Company {
    /// Every financial year from the books beginning to the current one (or the one after a closed latest year).
    pub async fn financial_years(&self) -> Result<Vec<FinancialYear>> {
        self.require(Perm::Reports)?;
        let info = self.info().await?;
        let last: Option<String> =
            sqlx::query_scalar("SELECT MAX(date) FROM vouchers WHERE cancelled=0")
                .fetch_one(&self.pool)
                .await?;
        let last = last
            .unwrap_or_else(|| info.books_from.clone())
            .max(info.books_from.clone());
        let closes: Vec<(String, String, String)> =
            sqlx::query_as("SELECT fy_end, closed_by, closed_at FROM year_closes")
                .fetch_all(&self.pool)
                .await?;
        let mut out = vec![];
        let mut start = fy_start_of(&info.fy_start, &info.books_from)?;
        let last_start = fy_start_of(&info.fy_start, &last)?;
        loop {
            let end = fy_end_of(&info.fy_start, &start)?;
            let close = closes.iter().find(|c| c.0 == end);
            let vouchers: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM vouchers WHERE cancelled=0 AND date BETWEEN ? AND ?",
            )
            .bind(&start)
            .bind(&end)
            .fetch_one(&self.pool)
            .await?;
            let net_profit = self.profit_and_loss(&start, &end).await?.net_profit;
            let closed = close.is_some();
            out.push(FinancialYear {
                start: start.clone(),
                end: end.clone(),
                vouchers,
                net_profit,
                closed,
                closed_by: close.map(|c| c.1.clone()).unwrap_or_default(),
                closed_at: close.map(|c| c.2.clone()).unwrap_or_default(),
            });
            // Stop after the year holding the last entry; if that one is closed, offer the next.
            if start >= last_start && !closed {
                break;
            }
            if start >= last_start && closed {
                let next = (parse(&end)? + chrono::Duration::days(1))
                    .format("%Y-%m-%d")
                    .to_string();
                let nend = fy_end_of(&info.fy_start, &next)?;
                out.push(FinancialYear {
                    start: next,
                    end: nend,
                    vouchers: 0,
                    net_profit: 0,
                    closed: false,
                    closed_by: String::new(),
                    closed_at: String::new(),
                });
                break;
            }
            start = (parse(&end)? + chrono::Duration::days(1))
                .format("%Y-%m-%d")
                .to_string();
        }
        Ok(out)
    }

    /// Net Dr balance of income/expense ledgers from financial years before the one containing `from`
    /// (zero in the first year, whose opening balances stay with the ledgers).
    pub(crate) async fn pl_brought_forward(&self, from: &str) -> Result<i64> {
        let info = self.info().await?;
        let fy_start = fy_start_of(&info.fy_start, from)?;
        if fy_start <= info.books_from {
            return Ok(0);
        }
        Ok(sqlx::query_scalar(
            "SELECT COALESCE(SUM(l.opening),0) + COALESCE((SELECT SUM(j.amount) FROM journal_lines j JOIN vouchers v ON v.id=j.voucher_id
                 JOIN ledgers l2 ON l2.id=j.ledger_id JOIN account_groups g2 ON g2.id=l2.group_id
                 WHERE g2.nature IN ('Income','Expenses') AND v.cancelled=0 AND v.in_books=1 AND v.date < ?1),0)
             FROM ledgers l JOIN account_groups g ON g.id=l.group_id WHERE g.nature IN ('Income','Expenses')",
        ).bind(&fy_start).fetch_one(&self.pool).await?)
    }

    /// Things worth a look before closing `fy_end`. Warnings never block the close.
    pub async fn close_checklist(&self, fy_end: &str) -> Result<Vec<String>> {
        self.require(Perm::ManageCompany)?;
        let fy = self.year_for_end(fy_end).await?;
        let mut w = vec![];
        let groups = self.groups().await?;
        let cash = descendants(&groups, &["Cash-in-Hand"]);
        for b in self.balances(&fy.start, &fy.end).await? {
            if cash.contains(&b.group_id) && b.bal.closing < 0 {
                w.push(format!(
                    "Cash ledger '{}' has a credit balance at year end",
                    b.name
                ));
            }
        }
        let neg = self
            .stock_summary(&fy.start, &fy.end)
            .await?
            .into_iter()
            .filter(|r| r.closing.qty < 0)
            .count();
        if neg > 0 {
            w.push(format!("{neg} stock item(s) have negative closing stock"));
        }
        let unrec: i64 = sqlx::query_scalar(
            "WITH RECURSIVE b(id) AS (SELECT id FROM account_groups WHERE name IN ('Bank Accounts','Bank OD A/c')
               UNION SELECT g.id FROM account_groups g JOIN b ON g.parent_id=b.id)
             SELECT COUNT(DISTINCT v.id || '-' || j.ledger_id) FROM journal_lines j JOIN vouchers v ON v.id=j.voucher_id
             JOIN ledgers l ON l.id=j.ledger_id
             WHERE l.group_id IN (SELECT id FROM b) AND v.cancelled=0 AND v.in_books=1 AND v.date<=?1
               AND NOT EXISTS (SELECT 1 FROM bank_recon r WHERE r.voucher_id=v.id AND r.ledger_id=j.ledger_id)",
        ).bind(&fy.end).fetch_one(&self.pool).await?;
        if unrec > 0 {
            w.push(format!("{unrec} bank entries are not reconciled"));
        }
        let fx = self
            .forex_position(&fy.end)
            .await?
            .into_iter()
            .filter(|r| r.difference.is_some_and(|d| d != 0))
            .count();
        if fx > 0 {
            w.push(format!("{fx} foreign-currency ledger(s) differ from their value at the closing rate; post an exchange-difference journal if required"));
        }
        Ok(w)
    }

    async fn year_for_end(&self, fy_end: &str) -> Result<FinancialYear> {
        self.financial_years()
            .await?
            .into_iter()
            .find(|y| y.end == fy_end)
            .ok_or_else(|| {
                crate::Error::Invalid(format!(
                    "{fy_end} is not the last day of a financial year of this company"
                ))
            })
    }

    /// Close a financial year: it must be the earliest open one. Locks the books through `fy_end`.
    pub async fn close_year(&self, fy_end: &str) -> Result<()> {
        self.require(Perm::ManageCompany)?;
        let years = self.financial_years().await?;
        let fy = years.iter().find(|y| y.end == fy_end).ok_or_else(|| {
            crate::Error::Invalid(format!(
                "{fy_end} is not the last day of a financial year of this company"
            ))
        })?;
        if fy.closed {
            return invalid("That financial year is already closed");
        }
        if let Some(open) = years.iter().find(|y| !y.closed && y.end.as_str() < fy_end) {
            return invalid(format!(
                "Close the earlier year {} to {} first",
                open.start, open.end
            ));
        }
        let user = self.username();
        sqlx::query("INSERT INTO year_closes (fy_end, closed_by, net_profit) VALUES (?,?,?)")
            .bind(fy_end)
            .bind(&user)
            .bind(fy.net_profit)
            .execute(&self.pool)
            .await?;
        sqlx::query("UPDATE company SET lock_date=? WHERE id=1")
            .bind(fy_end)
            .execute(&self.pool)
            .await?;
        self.audit(
            "close year",
            "company",
            None,
            &format!(
                "{} to {} closed; net profit {}",
                fy.start, fy.end, fy.net_profit
            ),
        )
        .await
    }

    /// Reopen the most recently closed year (and only that one).
    pub async fn reopen_year(&self, fy_end: &str) -> Result<()> {
        self.require(Perm::ManageCompany)?;
        let latest: Option<String> = sqlx::query_scalar("SELECT MAX(fy_end) FROM year_closes")
            .fetch_one(&self.pool)
            .await?;
        if latest.as_deref() != Some(fy_end) {
            return invalid("Only the most recently closed financial year can be reopened");
        }
        if self.lock_date().await?.is_some_and(|l| l.as_str() > fy_end) {
            return invalid("The books are locked beyond this year; remove that lock first");
        }
        sqlx::query("DELETE FROM year_closes WHERE fy_end=?")
            .bind(fy_end)
            .execute(&self.pool)
            .await?;
        let prev: Option<String> = sqlx::query_scalar("SELECT MAX(fy_end) FROM year_closes")
            .fetch_one(&self.pool)
            .await?;
        sqlx::query("UPDATE company SET lock_date=? WHERE id=1")
            .bind(&prev)
            .execute(&self.pool)
            .await?;
        self.audit("reopen year", "company", None, fy_end).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn year_boundaries() {
        assert_eq!(
            fy_start_of("2024-04-01", "2025-03-31").unwrap(),
            "2024-04-01"
        );
        assert_eq!(
            fy_start_of("2024-04-01", "2025-04-01").unwrap(),
            "2025-04-01"
        );
        assert_eq!(
            fy_start_of("2024-04-01", "2024-01-15").unwrap(),
            "2023-04-01"
        );
        assert_eq!(fy_end_of("2024-04-01", "2025-04-01").unwrap(), "2026-03-31");
        // calendar-year company, leap year
        assert_eq!(fy_end_of("2024-01-01", "2024-01-01").unwrap(), "2024-12-31");
        assert_eq!(
            fy_start_of("2024-01-01", "2024-02-29").unwrap(),
            "2024-01-01"
        );
        assert!(fy_start_of("2024-04-01", "nope").is_err());
    }
}
