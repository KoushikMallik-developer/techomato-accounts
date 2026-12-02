//! Payroll: employees and a monthly run that posts one salary journal.
//! Earned pay = monthly gross prorated for unpaid days; deduction = a percentage of earned pay.
use crate::{invalid, Company, Perm, Result, VoucherInput};
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use techomato_engine::voucher::Line;

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Employee {
    pub id: i64,
    pub name: String,
    pub monthly_gross: i64,
    pub deduction_bp: i64,
    pub active: bool,
}

#[derive(Debug, Deserialize)]
pub struct EmployeeInput {
    pub id: Option<i64>,
    pub name: String,
    pub monthly_gross: i64,
    pub deduction_bp: i64,
    pub active: bool,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct PayrollLine {
    pub employee_id: i64,
    pub name: String,
    pub unpaid_days: i64,
    pub gross: i64,
    pub deduction: i64,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct PayrollRun {
    pub month: String,
    pub voucher_id: i64,
    pub gross: i64,
    pub deduction: i64,
}

/// `amount * num / den`, rounded half away from zero (all inputs non-negative here).
pub(crate) fn ratio(amount: i64, num: i64, den: i64) -> i64 {
    ((amount as i128 * num as i128 * 2 + den as i128) / (den as i128 * 2)) as i64
}

impl Company {
    pub async fn employees(&self) -> Result<Vec<Employee>> {
        self.require(Perm::Reports)?;
        Ok(sqlx::query_as(
            "SELECT id,name,monthly_gross,deduction_bp,active FROM employees ORDER BY name",
        )
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn save_employee(&self, e: EmployeeInput) -> Result<i64> {
        self.require(Perm::Masters)?;
        let name = e.name.trim();
        if name.is_empty() {
            return invalid("Employee name is required");
        }
        if e.monthly_gross < 0 || !(0..=10_000).contains(&e.deduction_bp) {
            return invalid("Gross pay cannot be negative and the deduction must be 0 to 100%");
        }
        let dup: Option<i64> = sqlx::query_scalar("SELECT id FROM employees WHERE name=?")
            .bind(name)
            .fetch_optional(&self.pool)
            .await?;
        if dup.is_some_and(|d| Some(d) != e.id) {
            return invalid(format!("Employee '{name}' already exists"));
        }
        let id = match e.id {
            Some(id) => {
                sqlx::query("UPDATE employees SET name=?,monthly_gross=?,deduction_bp=?,active=? WHERE id=?")
                    .bind(name).bind(e.monthly_gross).bind(e.deduction_bp).bind(e.active).bind(id)
                    .execute(&self.pool).await?;
                id
            }
            None => sqlx::query(
                "INSERT INTO employees (name,monthly_gross,deduction_bp,active) VALUES (?,?,?,?)",
            )
            .bind(name)
            .bind(e.monthly_gross)
            .bind(e.deduction_bp)
            .bind(e.active)
            .execute(&self.pool)
            .await?
            .last_insert_rowid(),
        };
        self.audit("save", "employee", Some(id), name).await?;
        Ok(id)
    }

    pub async fn payroll_runs(&self) -> Result<Vec<PayrollRun>> {
        self.require(Perm::Reports)?;
        Ok(sqlx::query_as(
            "SELECT r.month,r.voucher_id,SUM(l.gross) gross,SUM(l.deduction) deduction
             FROM payroll_runs r JOIN payroll_lines l ON l.month=r.month GROUP BY r.month ORDER BY r.month DESC",
        )
        .fetch_all(&self.pool)
        .await?)
    }

    /// Payslip data for one run.
    pub async fn payroll_lines(&self, month: &str) -> Result<Vec<PayrollLine>> {
        self.require(Perm::Reports)?;
        Ok(sqlx::query_as(
            "SELECT l.employee_id,e.name,l.unpaid_days,l.gross,l.deduction FROM payroll_lines l
             JOIN employees e ON e.id=l.employee_id WHERE l.month=? ORDER BY e.name",
        )
        .bind(month)
        .fetch_all(&self.pool)
        .await?)
    }

    /// Run payroll for `month` ("YYYY-MM"): Dr salary expense, Cr salary payable (net) and Cr deductions payable,
    /// dated the month's last day. `unpaid` lists (employee, unpaid days); everyone active is paid.
    /// A month can be run once, unless its voucher was cancelled.
    pub async fn run_payroll(
        &self,
        month: &str,
        expense: i64,
        payable: i64,
        deductions: i64,
        unpaid: &[(i64, i64)],
    ) -> Result<i64> {
        self.require(Perm::VoucherCreate)?;
        let first = NaiveDate::parse_from_str(&format!("{month}-01"), "%Y-%m-%d")
            .map_err(|_| crate::Error::Invalid(format!("'{month}' is not a month (YYYY-MM)")))?;
        let next = if first.month() == 12 {
            NaiveDate::from_ymd_opt(first.year() + 1, 1, 1)
        } else {
            NaiveDate::from_ymd_opt(first.year(), first.month() + 1, 1)
        }
        .expect("valid date");
        let last = next.pred_opt().expect("valid date");
        let dim = last.day() as i64;

        let prior: Option<(i64, bool)> = sqlx::query_as(
            "SELECT r.voucher_id,v.cancelled FROM payroll_runs r JOIN vouchers v ON v.id=r.voucher_id WHERE r.month=?",
        )
        .bind(month)
        .fetch_optional(&self.pool)
        .await?;
        match prior {
            Some((_, false)) => {
                return invalid(format!("Payroll for {month} has already been run"))
            }
            Some((_, true)) => {
                sqlx::query("DELETE FROM payroll_runs WHERE month=?")
                    .bind(month)
                    .execute(&self.pool)
                    .await?;
            }
            None => {}
        }
        let staff: Vec<Employee> = self
            .employees()
            .await?
            .into_iter()
            .filter(|e| e.active)
            .collect();
        if staff.is_empty() {
            return invalid("No active employees");
        }
        let mut lines = vec![];
        for e in &staff {
            let u = unpaid.iter().find(|(id, _)| *id == e.id).map_or(0, |x| x.1);
            if !(0..=dim).contains(&u) {
                return invalid(format!(
                    "Unpaid days for {} must be between 0 and {dim}",
                    e.name
                ));
            }
            let gross = ratio(e.monthly_gross, dim - u, dim);
            lines.push((e.id, u, gross, ratio(gross, e.deduction_bp, 10_000)));
        }
        let gross: i64 = lines.iter().map(|l| l.2).sum();
        let ded: i64 = lines.iter().map(|l| l.3).sum();
        if gross == 0 {
            return invalid("Nothing to pay this month");
        }
        let mut jl = vec![
            Line {
                ledger_id: expense,
                amount: gross,
            },
            Line {
                ledger_id: payable,
                amount: -(gross - ded),
            },
        ];
        if ded > 0 {
            jl.push(Line {
                ledger_id: deductions,
                amount: -ded,
            });
        }
        let jtype: i64 = sqlx::query_scalar("SELECT id FROM voucher_types WHERE name='Journal'")
            .fetch_one(&self.pool)
            .await?;
        let vid = self
            .save_voucher(VoucherInput {
                id: None,
                voucher_type_id: jtype,
                number: String::new(),
                date: last.to_string(),
                reference: format!("Payroll {month}"),
                narration: format!("Salary for {month}"),
                lines: jl,
                invoice: None,
                bills: vec![],
                stock: vec![],
                cost: vec![],
                forex: vec![],
                extra: Default::default(),
            })
            .await?;
        sqlx::query("INSERT INTO payroll_runs (month,voucher_id,created_by) VALUES (?,?,?)")
            .bind(month)
            .bind(vid)
            .bind(self.username())
            .execute(&self.pool)
            .await?;
        for (emp, u, g, d) in lines {
            sqlx::query("INSERT INTO payroll_lines (month,employee_id,unpaid_days,gross,deduction) VALUES (?,?,?,?,?)")
                .bind(month).bind(emp).bind(u).bind(g).bind(d)
                .execute(&self.pool).await?;
        }
        self.audit("payroll", "voucher", Some(vid), month).await?;
        Ok(vid)
    }
}

#[cfg(test)]
mod tests {
    use super::ratio;
    #[test]
    fn proration_rounds_half_away() {
        assert_eq!(ratio(3_000_000, 29, 30), 2_900_000);
        assert_eq!(ratio(1, 1, 2), 1); // 0.5 -> 1
        assert_eq!(ratio(100_001, 1, 10_000), 10);
    }
}
