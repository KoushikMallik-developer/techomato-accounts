//! Cost centres: masters, validation of line allocations, and summaries.
use crate::{invalid, Company, Perm, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct CostCentre {
    pub id: i64,
    pub name: String,
    pub parent_id: Option<i64>,
}

/// Part of a journal line's amount booked to a cost centre. `line` indexes `VoucherInput::lines`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CostAlloc {
    pub line: usize,
    pub cost_centre_id: i64,
    pub amount: i64,
}

#[derive(Debug, Serialize)]
pub struct CostRow {
    pub id: i64,
    /// "Parent / Child".
    pub path: String,
    pub debit: i64,
    pub credit: i64,
}

impl Company {
    pub async fn cost_centres(&self) -> Result<Vec<CostCentre>> {
        self.require_login()?;
        Ok(
            sqlx::query_as("SELECT id,name,parent_id FROM cost_centres ORDER BY name")
                .fetch_all(&self.pool)
                .await?,
        )
    }

    pub async fn save_cost_centre(
        &self,
        id: Option<i64>,
        name: &str,
        parent_id: Option<i64>,
    ) -> Result<i64> {
        self.require(Perm::Masters)?;
        let name = name.trim();
        if name.is_empty() {
            return invalid("Cost centre name is required");
        }
        let all = self.cost_centres().await?;
        if let Some(p) = parent_id {
            if !all.iter().any(|c| c.id == p) {
                return invalid("Parent cost centre not found");
            }
            // Walk up from the parent: reaching `id` would make a loop.
            let mut cur = Some(p);
            while let Some(c) = cur {
                if Some(c) == id {
                    return invalid("A cost centre cannot be placed under itself or its children");
                }
                cur = all.iter().find(|x| x.id == c).and_then(|x| x.parent_id);
            }
        }
        let dup = |e: sqlx::Error| match &e {
            sqlx::Error::Database(d) if d.message().contains("UNIQUE") => {
                crate::Error::Invalid(format!("A cost centre named '{name}' already exists"))
            }
            _ => e.into(),
        };
        let id = match id {
            Some(id) => {
                sqlx::query("UPDATE cost_centres SET name=?, parent_id=? WHERE id=?")
                    .bind(name)
                    .bind(parent_id)
                    .bind(id)
                    .execute(&self.pool)
                    .await
                    .map_err(dup)?;
                id
            }
            None => sqlx::query("INSERT INTO cost_centres (name,parent_id) VALUES (?,?)")
                .bind(name)
                .bind(parent_id)
                .execute(&self.pool)
                .await
                .map_err(dup)?
                .last_insert_rowid(),
        };
        self.audit("save", "cost centre", Some(id), name).await?;
        Ok(id)
    }

    pub async fn delete_cost_centre(&self, id: i64) -> Result<()> {
        self.require(Perm::Masters)?;
        let used: i64 = sqlx::query_scalar("SELECT (SELECT COUNT(*) FROM cost_allocations WHERE cost_centre_id=?1) + (SELECT COUNT(*) FROM cost_centres WHERE parent_id=?1)")
            .bind(id).fetch_one(&self.pool).await?;
        if used > 0 {
            return invalid("Cost centre has sub-centres or allocations and cannot be deleted");
        }
        sqlx::query("DELETE FROM cost_centres WHERE id=?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        self.audit("delete", "cost centre", Some(id), "").await
    }

    /// Allocations must sit on profit-and-loss ledger lines and split each line exactly.
    pub(crate) async fn check_cost(
        &self,
        lines: &[techomato_engine::voucher::Line],
        cost: &[CostAlloc],
    ) -> Result<()> {
        if cost.is_empty() {
            return Ok(());
        }
        let centres = self.cost_centres().await?;
        let ledgers = self.ledgers().await?;
        let groups = self.groups().await?;
        let mut sums: HashMap<usize, i64> = HashMap::new();
        for a in cost {
            let Some(line) = lines.get(a.line) else {
                return invalid("Cost allocation refers to a line that does not exist");
            };
            if !centres.iter().any(|c| c.id == a.cost_centre_id) {
                return invalid("Cost centre not found");
            }
            if a.amount == 0 || (a.amount > 0) != (line.amount > 0) {
                return invalid(
                    "A cost allocation must have the same Dr/Cr side as its line and be non-zero",
                );
            }
            let pl = ledgers
                .iter()
                .find(|l| l.id == line.ledger_id)
                .and_then(|l| groups.iter().find(|g| g.id == l.group_id))
                .is_some_and(|g| g.nature == "Income" || g.nature == "Expenses");
            if !pl {
                return invalid("Cost centres apply to income and expense ledgers only");
            }
            *sums.entry(a.line).or_default() += a.amount;
        }
        for (line, sum) in sums {
            if sum != lines[line].amount {
                return invalid(format!(
                    "Cost allocations of line {} total {} but the line is {}",
                    line + 1,
                    sum,
                    lines[line].amount
                ));
            }
        }
        Ok(())
    }

    pub async fn cost_allocations(&self, voucher_id: i64) -> Result<Vec<CostAlloc>> {
        self.require_any(&[Perm::VoucherCreate, Perm::VoucherAlter, Perm::Reports])?;
        Ok(sqlx::query_as::<_, (i64, i64, i64)>("SELECT line_no,cost_centre_id,amount FROM cost_allocations WHERE voucher_id=? ORDER BY id")
            .bind(voucher_id).fetch_all(&self.pool).await?
            .into_iter().map(|(l, c, a)| CostAlloc { line: l as usize, cost_centre_id: c, amount: a }).collect())
    }

    /// Per cost centre (own + sub-centres): total debits and credits booked in the period.
    pub async fn cost_centre_summary(&self, from: &str, to: &str) -> Result<Vec<CostRow>> {
        self.require(Perm::Reports)?;
        crate::reports::check_period(from, to)?;
        let own: Vec<(i64, i64, i64)> = sqlx::query_as(
            "SELECT a.cost_centre_id, COALESCE(SUM(CASE WHEN a.amount>0 THEN a.amount END),0), COALESCE(SUM(CASE WHEN a.amount<0 THEN -a.amount END),0)
             FROM cost_allocations a JOIN vouchers v ON v.id=a.voucher_id
             WHERE v.cancelled=0 AND v.in_books=1 AND v.date BETWEEN ? AND ? GROUP BY a.cost_centre_id",
        ).bind(from).bind(to).fetch_all(&self.pool).await?;
        let all = self.cost_centres().await?;
        let path = |mut id: i64| {
            let mut parts = vec![];
            loop {
                let c = all.iter().find(|c| c.id == id).expect("centre exists");
                parts.push(c.name.clone());
                match c.parent_id {
                    Some(p) => id = p,
                    None => break,
                }
            }
            parts.reverse();
            parts.join(" / ")
        };
        let rolls_into = |mut id: i64, target: i64| loop {
            if id == target {
                return true;
            }
            match all.iter().find(|c| c.id == id).and_then(|c| c.parent_id) {
                Some(p) => id = p,
                None => return false,
            }
        };
        let mut rows: Vec<CostRow> = all
            .iter()
            .map(|c| CostRow {
                id: c.id,
                path: path(c.id),
                debit: own
                    .iter()
                    .filter(|o| rolls_into(o.0, c.id))
                    .map(|o| o.1)
                    .sum(),
                credit: own
                    .iter()
                    .filter(|o| rolls_into(o.0, c.id))
                    .map(|o| o.2)
                    .sum(),
            })
            .collect();
        rows.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(rows)
    }

    /// Ledger-wise breakup of one cost centre (including its sub-centres).
    pub async fn cost_centre_breakup(
        &self,
        id: i64,
        from: &str,
        to: &str,
    ) -> Result<Vec<(String, i64, i64)>> {
        self.require(Perm::Reports)?;
        crate::reports::check_period(from, to)?;
        Ok(sqlx::query_as(
            "WITH RECURSIVE sub(id) AS (SELECT ?1 UNION SELECT c.id FROM cost_centres c JOIN sub s ON c.parent_id=s.id)
             SELECT l.name, COALESCE(SUM(CASE WHEN a.amount>0 THEN a.amount END),0), COALESCE(SUM(CASE WHEN a.amount<0 THEN -a.amount END),0)
             FROM cost_allocations a JOIN vouchers v ON v.id=a.voucher_id
             JOIN journal_lines j ON j.voucher_id=a.voucher_id AND j.line_no=a.line_no JOIN ledgers l ON l.id=j.ledger_id
             WHERE a.cost_centre_id IN (SELECT id FROM sub) AND v.cancelled=0 AND v.in_books=1 AND v.date BETWEEN ?2 AND ?3
             GROUP BY l.id ORDER BY l.name",
        ).bind(id).bind(from).bind(to).fetch_all(&self.pool).await?)
    }
}
