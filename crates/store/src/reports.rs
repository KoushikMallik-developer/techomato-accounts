//! Reports. All figures are derived from posted (non-cancelled, in-books) journal lines.
use crate::masters::to_engine_groups;
use crate::vouchers::OPENING_BILL;
use crate::{check_date, invalid, Company, Perm, Result};
use serde::Serialize;
use techomato_engine::bills::{self, Allocation, Movement, OpenBill, RefType};
use techomato_engine::statements::{self, Bal, LedgerBal, Row};

/// SQL predicate for lines that affect the books.
const POSTED: &str = "v.cancelled=0 AND v.in_books=1";

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct DayBookRow {
    pub id: i64,
    pub date: String,
    pub voucher_type: String,
    pub base_type: String,
    pub number: String,
    pub particulars: String,
    pub narration: String,
    pub amount: i64,
    pub cancelled: bool,
    pub optional: bool,
    pub post_dated: bool,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct LedgerReportRow {
    pub voucher_id: i64,
    pub date: String,
    pub voucher_type: String,
    pub number: String,
    pub particulars: String,
    pub debit: i64,
    pub credit: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LedgerReport {
    pub ledger: String,
    pub opening: i64,
    pub rows: Vec<LedgerReportRow>,
    pub total_debit: i64,
    pub total_credit: i64,
    pub closing: i64,
}

pub(crate) fn check_period(from: &str, to: &str) -> Result<()> {
    check_date(from)?;
    check_date(to)?;
    if from > to {
        return invalid("Period start is after period end");
    }
    Ok(())
}

impl Company {
    /// Every ledger's opening (at `from`), period debits/credits and closing (at `to`).
    pub async fn balances(&self, from: &str, to: &str) -> Result<Vec<LedgerBal>> {
        self.require(Perm::Reports)?;
        self.compute_balances(from, to).await
    }

    pub(crate) async fn compute_balances(&self, from: &str, to: &str) -> Result<Vec<LedgerBal>> {
        check_period(from, to)?;
        // Income and expense ledgers restart every financial year: only the part of this year
        // before `from` counts as their opening (earlier years are carried as P&L brought forward).
        let info = self.info().await?;
        let fy_start = crate::year::fy_start_of(&info.fy_start, from)?;
        let keeps_opening = fy_start <= info.books_from;
        let sql = format!(
            "SELECT l.id, l.group_id, l.name, l.opening,
               COALESCE(SUM(CASE WHEN v.date < ?1 THEN j.amount END),0),
               COALESCE(SUM(CASE WHEN v.date BETWEEN ?1 AND ?2 AND j.amount>0 THEN j.amount END),0),
               COALESCE(SUM(CASE WHEN v.date BETWEEN ?1 AND ?2 AND j.amount<0 THEN -j.amount END),0),
               g.nature IN ('Income','Expenses'),
               COALESCE(SUM(CASE WHEN v.date < ?3 THEN j.amount END),0)
             FROM ledgers l JOIN account_groups g ON g.id=l.group_id
             LEFT JOIN journal_lines j ON j.ledger_id=l.id
             LEFT JOIN vouchers v ON v.id=j.voucher_id AND {POSTED}
             GROUP BY l.id ORDER BY l.name"
        );
        #[allow(clippy::type_complexity)]
        let rows: Vec<(i64, i64, String, i64, i64, i64, i64, bool, i64)> = sqlx::query_as(&sql)
            .bind(from)
            .bind(to)
            .bind(&fy_start)
            .fetch_all(&self.pool)
            .await?;
        Ok(rows
            .into_iter()
            .map(
                |(id, group_id, name, opening, before, debit, credit, is_pl, before_fy)| {
                    let opening = if is_pl {
                        (if keeps_opening { opening } else { 0 }) + before - before_fy
                    } else {
                        opening + before
                    };
                    LedgerBal {
                        id,
                        group_id,
                        name,
                        bal: Bal {
                            opening,
                            debit,
                            credit,
                            closing: opening + debit - credit,
                        },
                    }
                },
            )
            .collect())
    }

    /// Trial balance (group = None) or group summary drill-down.
    pub async fn trial_balance(
        &self,
        from: &str,
        to: &str,
        group: Option<i64>,
    ) -> Result<Vec<Row>> {
        let groups = to_engine_groups(&self.groups().await?);
        let mut rows = statements::summary(&groups, &self.balances(from, to).await?, group);
        // Earlier years' profit appears as an opening line so the trial balance still totals nil.
        let bf = self.pl_brought_forward(from).await?;
        if group.is_none() && bf != 0 {
            rows.push(statements::Row {
                kind: "group",
                id: 0,
                name: "Profit & Loss A/c (brought forward)".into(),
                bal: statements::Bal {
                    opening: bf,
                    debit: 0,
                    credit: 0,
                    closing: bf,
                },
            });
        }
        Ok(rows)
    }

    pub async fn profit_and_loss(&self, from: &str, to: &str) -> Result<statements::ProfitAndLoss> {
        let groups = to_engine_groups(&self.groups().await?);
        let balances = self.balances(from, to).await?;
        let (_, opening, closing) = self.stock_for_period(from, to).await?;
        Ok(statements::profit_and_loss(
            &groups,
            &balances,
            statements::Stock { opening, closing },
        ))
    }

    pub async fn balance_sheet(&self, from: &str, to: &str) -> Result<statements::BalanceSheet> {
        let groups = to_engine_groups(&self.groups().await?);
        let balances = self.balances(from, to).await?;
        let (opening, _, closing) = self.stock_for_period(from, to).await?;
        let bf = self.pl_brought_forward(from).await?;
        Ok(statements::balance_sheet(
            &groups,
            &balances,
            statements::Stock { opening, closing },
            bf,
        ))
    }

    /// Day Book / register. `voucher_type` filters to one type (register view).
    pub async fn day_book(
        &self,
        from: &str,
        to: &str,
        voucher_type: Option<i64>,
    ) -> Result<Vec<DayBookRow>> {
        self.require_any(&[Perm::Reports, Perm::VoucherCreate])?;
        check_period(from, to)?;
        Ok(sqlx::query_as(
            "WITH RECURSIVE cash_bank(id) AS (
               SELECT id FROM account_groups WHERE name IN ('Cash-in-Hand','Bank Accounts','Bank OD A/c')
               UNION SELECT g.id FROM account_groups g JOIN cash_bank c ON g.parent_id=c.id)
             SELECT v.id, v.date, t.name AS voucher_type, t.base_type, v.number,
               COALESCE(p.name, (SELECT l.name FROM journal_lines j JOIN ledgers l ON l.id=j.ledger_id WHERE j.voucher_id=v.id ORDER BY l.group_id IN (SELECT id FROM cash_bank), j.line_no LIMIT 1),
                        (SELECT i.name FROM inventory_lines il JOIN stock_items i ON i.id=il.item_id WHERE il.voucher_id=v.id ORDER BY il.line_no LIMIT 1), '') AS particulars,
               v.narration,
               COALESCE((SELECT SUM(amount) FROM journal_lines WHERE voucher_id=v.id AND amount>0),
                        (SELECT SUM(amount) FROM inventory_lines WHERE voucher_id=v.id AND qty>0), 0) AS amount,
               v.cancelled, v.optional, v.post_dated
             FROM vouchers v JOIN voucher_types t ON t.id=v.voucher_type_id
             LEFT JOIN ledgers p ON p.id=v.party_ledger_id
             WHERE v.date BETWEEN ?1 AND ?2 AND (?3 IS NULL OR v.voucher_type_id=?3)
             ORDER BY v.date, v.id",
        ).bind(from).bind(to).bind(voucher_type).fetch_all(&self.pool).await?)
    }

    /// Ids of the vouchers that touch any ledger under `group_id` (sub-groups included) within the dates.
    pub async fn group_voucher_ids(&self, group_id: i64, from: &str, to: &str) -> Result<Vec<i64>> {
        self.require(Perm::Reports)?;
        check_period(from, to)?;
        Ok(sqlx::query_scalar(
            "WITH RECURSIVE sub(id) AS (SELECT id FROM account_groups WHERE id=?1
               UNION SELECT g.id FROM account_groups g JOIN sub s ON g.parent_id=s.id)
             SELECT DISTINCT v.id FROM vouchers v JOIN journal_lines j ON j.voucher_id=v.id JOIN ledgers l ON l.id=j.ledger_id
             WHERE l.group_id IN (SELECT id FROM sub) AND v.date BETWEEN ?2 AND ?3 ORDER BY v.id",
        ).bind(group_id).bind(from).bind(to).fetch_all(&self.pool).await?)
    }

    /// Ledger account with running opening/closing over a period.
    pub async fn ledger_report(
        &self,
        ledger_id: i64,
        from: &str,
        to: &str,
    ) -> Result<LedgerReport> {
        let bal = self
            .balances(from, to)
            .await?
            .into_iter()
            .find(|l| l.id == ledger_id)
            .ok_or_else(|| crate::Error::Invalid("Ledger not found".into()))?;
        let sql = format!(
            "SELECT v.id AS voucher_id, v.date, t.name AS voucher_type, v.number,
               COALESCE((SELECT GROUP_CONCAT(l.name, ', ') FROM journal_lines o JOIN ledgers l ON l.id=o.ledger_id
                         WHERE o.voucher_id=v.id AND o.ledger_id<>j.ledger_id AND (o.amount>0) <> (j.amount>0)), '') AS particulars,
               CASE WHEN j.amount>0 THEN j.amount ELSE 0 END AS debit,
               CASE WHEN j.amount<0 THEN -j.amount ELSE 0 END AS credit
             FROM journal_lines j JOIN vouchers v ON v.id=j.voucher_id AND {POSTED}
             JOIN voucher_types t ON t.id=v.voucher_type_id
             WHERE j.ledger_id=?1 AND v.date BETWEEN ?2 AND ?3
             ORDER BY v.date, v.id, j.line_no"
        );
        let rows = sqlx::query_as(&sql)
            .bind(ledger_id)
            .bind(from)
            .bind(to)
            .fetch_all(&self.pool)
            .await?;
        Ok(LedgerReport {
            ledger: bal.name,
            opening: bal.bal.opening,
            rows,
            total_debit: bal.bal.debit,
            total_credit: bal.bal.credit,
            closing: bal.bal.closing,
        })
    }
}

/// One outstanding bill, shown positive on the report's normal side
/// (Dr for receivables, Cr for payables). The On Account row has an empty name.
#[derive(Debug, Clone, Serialize)]
pub struct OutstandingRow {
    pub ledger_id: i64,
    pub ledger: String,
    pub name: String,
    pub date: String,
    pub due_date: Option<String>,
    pub pending: i64,
    pub age_days: i64,
    pub overdue_days: i64,
    pub bucket: &'static str,
    pub voucher_id: Option<i64>,
}

/// ledger_id, bill name, ref type, date, due date, amount, voucher id
type MovementRow = (
    i64,
    String,
    String,
    String,
    Option<String>,
    i64,
    Option<i64>,
);

impl Company {
    /// Bill movements (posted allocations + opening bills) up to `as_of`, optionally for one
    /// ledger and excluding one voucher (the one being altered).
    async fn bill_movements(
        &self,
        ledger: Option<i64>,
        as_of: &str,
        exclude: Option<i64>,
    ) -> Result<Vec<Movement>> {
        let books_from = self.info().await?.books_from;
        let rows: Vec<MovementRow> = sqlx::query_as(
            "SELECT b.ledger_id, b.bill_name, b.ref_type, v.date, b.due_date, b.amount, v.id
             FROM bill_allocations b JOIN vouchers v ON v.id=b.voucher_id AND v.cancelled=0 AND v.in_books=1
             WHERE v.date <= ?1 AND (?2 IS NULL OR b.ledger_id=?2) AND (?3 IS NULL OR v.id<>?3)
             UNION ALL
             SELECT id, ?4, 'New', ?5, NULL, opening, NULL FROM ledgers
             WHERE bill_wise=1 AND opening<>0 AND (?2 IS NULL OR id=?2)",
        )
        .bind(as_of).bind(ledger).bind(exclude).bind(OPENING_BILL).bind(&books_from)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(
                |(ledger_id, name, t, date, due_date, amount, voucher_id)| Movement {
                    ledger_id,
                    name,
                    ref_type: RefType::parse(&t).unwrap_or(RefType::OnAccount),
                    date,
                    due_date,
                    amount,
                    voucher_id,
                },
            )
            .collect())
    }

    /// Closing balances at `as_of` excluding one voucher.
    async fn closings(
        &self,
        ledger: Option<i64>,
        as_of: &str,
        exclude: Option<i64>,
    ) -> Result<Vec<(i64, i64)>> {
        Ok(sqlx::query_as(
            "SELECT l.id, l.opening + COALESCE((SELECT SUM(j.amount) FROM journal_lines j JOIN vouchers v ON v.id=j.voucher_id
                 AND v.cancelled=0 AND v.in_books=1 WHERE j.ledger_id=l.id AND v.date<=?1 AND (?3 IS NULL OR v.id<>?3)),0)
             FROM ledgers l WHERE (?2 IS NULL OR l.id=?2)",
        )
        .bind(as_of).bind(ledger).bind(exclude)
        .fetch_all(&self.pool)
        .await?)
    }

    /// Pending bills of one ledger, for the bill-wise details screen.
    pub async fn pending_bills(
        &self,
        ledger_id: i64,
        as_of: &str,
        exclude_voucher: Option<i64>,
    ) -> Result<Vec<OpenBill>> {
        self.require_any(&[Perm::VoucherCreate, Perm::VoucherAlter, Perm::Reports])?;
        check_date(as_of)?;
        let moves = self
            .bill_movements(Some(ledger_id), as_of, exclude_voucher)
            .await?;
        let closings = self
            .closings(Some(ledger_id), as_of, exclude_voucher)
            .await?;
        Ok(bills::outstanding(&moves, &closings, as_of))
    }

    /// Suggested allocations for `amount` on `ledger_id`: oldest bills first, rest On Account.
    pub async fn suggest_bills(
        &self,
        ledger_id: i64,
        amount: i64,
        as_of: &str,
        exclude_voucher: Option<i64>,
    ) -> Result<Vec<Allocation>> {
        let open = self
            .pending_bills(ledger_id, as_of, exclude_voucher)
            .await?;
        Ok(bills::suggest(&open, amount))
    }

    /// Bill-wise receivables (Sundry Debtors) or payables (Sundry Creditors) as at `as_of`.
    /// Rows for each ledger always add up to its closing balance.
    pub async fn outstanding(&self, receivables: bool, as_of: &str) -> Result<Vec<OutstandingRow>> {
        self.require(Perm::Reports)?;
        check_date(as_of)?;
        let groups = self.groups().await?;
        let root = if receivables {
            "Sundry Debtors"
        } else {
            "Sundry Creditors"
        };
        let in_group = crate::masters::descendants(&groups, &[root]);
        let ledgers: Vec<_> = self
            .ledgers()
            .await?
            .into_iter()
            .filter(|l| in_group.contains(&l.group_id))
            .collect();
        let ids: std::collections::HashSet<i64> = ledgers.iter().map(|l| l.id).collect();
        let moves: Vec<Movement> = self
            .bill_movements(None, as_of, None)
            .await?
            .into_iter()
            .filter(|m| ids.contains(&m.ledger_id))
            .collect();
        let closings: Vec<(i64, i64)> = self
            .closings(None, as_of, None)
            .await?
            .into_iter()
            .filter(|(id, _)| ids.contains(id))
            .collect();
        let sign = if receivables { 1 } else { -1 };
        let mut rows: Vec<OutstandingRow> = bills::outstanding(&moves, &closings, as_of)
            .into_iter()
            .map(|b| OutstandingRow {
                ledger: ledgers
                    .iter()
                    .find(|l| l.id == b.ledger_id)
                    .map(|l| l.name.clone())
                    .unwrap_or_default(),
                ledger_id: b.ledger_id,
                bucket: bills::bucket(b.age_days),
                pending: sign * b.pending,
                name: b.name,
                date: b.date,
                due_date: b.due_date,
                age_days: b.age_days,
                overdue_days: b.overdue_days,
                voucher_id: b.voucher_id,
            })
            .collect();
        rows.sort_by(|a, b| {
            (a.ledger.to_lowercase(), a.date.is_empty(), &a.date).cmp(&(
                b.ledger.to_lowercase(),
                b.date.is_empty(),
                &b.date,
            ))
        });
        Ok(rows)
    }
}
