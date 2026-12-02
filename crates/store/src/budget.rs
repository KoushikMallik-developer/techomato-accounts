//! Budgets: an annual target per income/expense ledger, compared with what was actually booked.
use crate::year::{fy_end_of, fy_start_of};
use crate::{invalid, Company, Perm, Result};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct BudgetRow {
    pub ledger_id: i64,
    pub name: String,
    /// "Income" or "Expenses".
    pub nature: String,
    pub budget: i64,
    /// Booked so far in the year, as a positive figure for the ledger's own side.
    pub actual: i64,
}

impl Company {
    /// Set the budget for a ledger in the financial year containing `date`; 0 removes it.
    pub async fn save_budget(&self, ledger_id: i64, date: &str, amount: i64) -> Result<()> {
        self.require(Perm::Masters)?;
        if amount < 0 {
            return invalid("Budget cannot be negative");
        }
        let start = fy_start_of(&self.info().await?.fy_start, date)?;
        let nature: Option<String> = sqlx::query_scalar(
            "SELECT g.nature FROM ledgers l JOIN account_groups g ON g.id=l.group_id WHERE l.id=?",
        )
        .bind(ledger_id)
        .fetch_optional(&self.pool)
        .await?;
        if !matches!(nature.as_deref(), Some("Income" | "Expenses")) {
            return invalid("Budgets can only be set on income and expense ledgers");
        }
        if amount == 0 {
            sqlx::query("DELETE FROM budgets WHERE ledger_id=? AND fy_start=?")
        } else {
            sqlx::query("INSERT INTO budgets (amount,ledger_id,fy_start) VALUES (?3,?1,?2) ON CONFLICT(ledger_id,fy_start) DO UPDATE SET amount=excluded.amount")
        }
        .bind(ledger_id)
        .bind(&start)
        .bind(amount)
        .execute(&self.pool)
        .await?;
        self.audit(
            "budget",
            "ledger",
            Some(ledger_id),
            &format!("{start}: {amount}"),
        )
        .await
    }

    /// Budget against actuals for the financial year containing `date`. Only budgeted ledgers appear.
    pub async fn budget_report(&self, date: &str) -> Result<Vec<BudgetRow>> {
        self.require(Perm::Reports)?;
        let fy_start = self.info().await?.fy_start;
        let start = fy_start_of(&fy_start, date)?;
        let end = fy_end_of(&fy_start, &start)?;
        let bal = self.balances(&start, &end).await?;
        let rows: Vec<(i64, String, String, i64)> = sqlx::query_as(
            "SELECT l.id,l.name,g.nature,b.amount FROM budgets b JOIN ledgers l ON l.id=b.ledger_id
             JOIN account_groups g ON g.id=l.group_id WHERE b.fy_start=? ORDER BY l.name",
        )
        .bind(&start)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(ledger_id, name, nature, budget)| {
                let b = bal
                    .iter()
                    .find(|x| x.id == ledger_id)
                    .map(|x| x.bal.debit - x.bal.credit)
                    .unwrap_or(0);
                let actual = if nature == "Income" { -b } else { b };
                BudgetRow {
                    ledger_id,
                    name,
                    nature,
                    budget,
                    actual,
                }
            })
            .collect())
    }
}
