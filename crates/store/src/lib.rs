//! Per-company SQLite store. One `.tacc` file = one company (physical data isolation).
//! All business rules come from `techomato-engine`; this crate only persists and queries.
mod auth;
mod backup;
mod banking;
mod budget;
mod costing;
mod currency;
mod gst_rates;
mod gst_reports;
mod import;
mod inventory;
mod manufacturing;
mod masters;
mod payroll;
mod print;
mod reports;
mod vouchers;
mod year;

pub use auth::{Perm, Role, User, UserInput};
pub use backup::{inspect_backup, restore};
pub use banking::{parse_statement, BankBook, BankInstrument, BankRow, Cheque, StatementLine, StatementMatch};
pub use budget::BudgetRow;
pub use costing::{CostAlloc, CostCentre, CostRow};
pub use currency::{Currency, ExchangeRate, ForexRow, LineForex};
pub use gst_rates::GstRate;
pub use gst_reports::{B2csRow, GstRow, Gstr1, Gstr3b, HsnRow, NilRow, TaxTotals};
pub use import::{ImportPlan, ImportReport};
pub use inventory::{
    GodownStock, ItemVoucherRow, NamedNode, StockItem, StockItemInput, StockLine, StockSummaryRow,
    Unit,
};
pub use manufacturing::{Bom, BomComponent};
pub use masters::{Group, Ledger, LedgerInput, VoucherType};
pub use payroll::{Employee, EmployeeInput, PayrollLine, PayrollRun};
pub use print::{
    DocLine, DocParty, InvoiceDoc, PrintSettings, TaxSlab, VoucherDoc, VoucherDocLine,
};
pub use reports::{DayBookRow, LedgerReport, OutstandingRow};
pub use vouchers::{BankDetail, InvoiceInput, LineBills, Dispatch, VoucherDetail, VoucherExtra, VoucherInput};
pub use year::{fy_end_of, fy_start_of, FinancialYear};

use serde::{Deserialize, Serialize};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::Duration;
use techomato_engine::statements::Nature;
use techomato_engine::voucher::BaseType;

pub const EXTENSION: &str = "tacc";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Invalid(String),
    #[error("database error: {0}")]
    Db(#[from] sqlx::Error),
    #[error("schema migration failed: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
}

impl Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl From<String> for Error {
    fn from(s: String) -> Self {
        Error::Invalid(s)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn invalid<T>(msg: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(msg.into()))
}

pub(crate) fn check_date(d: &str) -> Result<()> {
    chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d")
        .map(|_| ())
        .map_err(|_| Error::Invalid(format!("'{d}' is not a valid date (YYYY-MM-DD)")))
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct CompanyInfo {
    pub name: String,
    pub mailing_name: String,
    pub address: String,
    pub state_code: String,
    pub country: String,
    pub gstin: String,
    pub pan: String,
    pub email: String,
    pub phone: String,
    /// First day of the financial year, YYYY-MM-DD (e.g. 2025-04-01).
    pub fy_start: String,
    pub books_from: String,
    pub currency: String,
}

impl CompanyInfo {
    fn validate(&mut self) -> Result<()> {
        self.name = self.name.trim().to_string();
        if self.name.is_empty() {
            return invalid("Company name is required");
        }
        check_date(&self.fy_start)?;
        check_date(&self.books_from)?;
        if self.books_from < self.fy_start {
            return invalid("Books cannot begin before the financial year starts");
        }
        self.gstin = self.gstin.trim().to_ascii_uppercase();
        if !self.gstin.is_empty() {
            techomato_engine::gst::validate_gstin(&self.gstin)?;
            if self.state_code.is_empty() {
                self.state_code = self.gstin[..2].to_string();
            } else if self.state_code != self.gstin[..2] {
                return invalid("Company state does not match the GSTIN state code");
            }
        }
        if !self.state_code.is_empty()
            && techomato_engine::gst::state_name(&self.state_code).is_none()
        {
            return invalid("Unknown state code");
        }
        if self.mailing_name.trim().is_empty() {
            self.mailing_name = self.name.clone();
        }
        if self.currency.trim().is_empty() {
            self.currency = "INR".into();
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CompanySummary {
    pub path: String,
    pub name: String,
    pub fy_start: String,
}

pub struct Company {
    /// Crate-private so every access goes through permission-checked methods.
    pub(crate) pool: SqlitePool,
    pub path: PathBuf,
    /// Logged-in user; None while logged out (or when security is off).
    pub(crate) user: Option<User>,
    /// True once the company has at least one user: login is then required.
    pub(crate) security: bool,
}

async fn connect(path: &Path, create: bool, read_only: bool) -> Result<SqlitePool> {
    let opts = SqliteConnectOptions::from_str(&format!("sqlite://{}", path.display()))?
        .create_if_missing(create)
        .read_only(read_only)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5))
        .synchronous(sqlx::sqlite::SqliteSynchronous::Full);
    Ok(SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(opts)
        .await?)
}

/// Primary groups: (name, nature, affects gross profit). Sub-groups: (name, parent).
const PRIMARY_GROUPS: &[(&str, Nature, bool)] = &[
    ("Capital Account", Nature::Liabilities, false),
    ("Loans (Liability)", Nature::Liabilities, false),
    ("Current Liabilities", Nature::Liabilities, false),
    ("Branch / Divisions", Nature::Liabilities, false),
    ("Suspense A/c", Nature::Liabilities, false),
    ("Fixed Assets", Nature::Assets, false),
    ("Investments", Nature::Assets, false),
    ("Current Assets", Nature::Assets, false),
    ("Misc. Expenses (ASSET)", Nature::Assets, false),
    ("Sales Accounts", Nature::Income, true),
    ("Direct Incomes", Nature::Income, true),
    ("Indirect Incomes", Nature::Income, false),
    ("Purchase Accounts", Nature::Expenses, true),
    ("Direct Expenses", Nature::Expenses, true),
    ("Indirect Expenses", Nature::Expenses, false),
];
const SUB_GROUPS: &[(&str, &str)] = &[
    ("Reserves & Surplus", "Capital Account"),
    ("Bank OD A/c", "Loans (Liability)"),
    ("Secured Loans", "Loans (Liability)"),
    ("Unsecured Loans", "Loans (Liability)"),
    ("Duties & Taxes", "Current Liabilities"),
    ("Provisions", "Current Liabilities"),
    ("Sundry Creditors", "Current Liabilities"),
    ("Bank Accounts", "Current Assets"),
    ("Cash-in-Hand", "Current Assets"),
    ("Deposits (Asset)", "Current Assets"),
    ("Loans & Advances (Asset)", "Current Assets"),
    ("Stock-in-Hand", "Current Assets"),
    ("Sundry Debtors", "Current Assets"),
];
pub(crate) const CASH_BANK_GROUPS: [&str; 3] = ["Cash-in-Hand", "Bank Accounts", "Bank OD A/c"];

impl Company {
    /// Create a new company file and seed its chart of accounts.
    pub async fn create(path: &Path, mut info: CompanyInfo) -> Result<Company> {
        info.validate()?;
        if path.exists() {
            return invalid(format!("{} already exists", path.display()));
        }
        let pool = connect(path, true, false).await?;
        sqlx::migrate!("./migrations").run(&pool).await?;
        let mut tx = pool.begin().await?;
        sqlx::query(
            "INSERT INTO company (id,name,mailing_name,address,state_code,country,gstin,pan,email,phone,fy_start,books_from,currency)
             VALUES (1,?,?,?,?,?,?,?,?,?,?,?,?)",
        )
        .bind(&info.name).bind(&info.mailing_name).bind(&info.address).bind(&info.state_code)
        .bind(&info.country).bind(&info.gstin).bind(&info.pan).bind(&info.email).bind(&info.phone)
        .bind(&info.fy_start).bind(&info.books_from).bind(&info.currency)
        .execute(&mut *tx).await?;
        for (name, nature, gp) in PRIMARY_GROUPS {
            sqlx::query("INSERT INTO account_groups (name,nature,affects_gross_profit,reserved) VALUES (?,?,?,1)")
                .bind(name).bind(nature.as_str()).bind(gp).execute(&mut *tx).await?;
        }
        for (name, parent) in SUB_GROUPS {
            sqlx::query(
                "INSERT INTO account_groups (name,parent_id,nature,affects_gross_profit,reserved)
                 SELECT ?, id, nature, affects_gross_profit, 1 FROM account_groups WHERE name = ?",
            )
            .bind(name)
            .bind(parent)
            .execute(&mut *tx)
            .await?;
        }
        for (name, group, tax) in [
            ("Cash", "Cash-in-Hand", None),
            ("CGST", "Duties & Taxes", Some("CGST")),
            ("SGST", "Duties & Taxes", Some("SGST")),
            ("IGST", "Duties & Taxes", Some("IGST")),
            ("Cess", "Duties & Taxes", Some("CESS")),
        ] {
            sqlx::query("INSERT INTO ledgers (name,group_id,tax_type) SELECT ?, id, ? FROM account_groups WHERE name = ?")
                .bind(name).bind(tax).bind(group).execute(&mut *tx).await?;
        }
        for b in BaseType::ALL {
            sqlx::query(
                "INSERT OR IGNORE INTO voucher_types (name,base_type,reserved) VALUES (?,?,1)",
            )
            .bind(b.name())
            .bind(b.name())
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        let c = Company {
            pool,
            path: path.to_path_buf(),
            user: None,
            security: false,
        };
        c.audit("create", "company", None, &info.name).await?;
        Ok(c)
    }

    /// Open an existing company file, applying pending schema migrations.
    /// Callers should back up first when `pending_migrations` reports work to do.
    pub async fn open(path: &Path) -> Result<Company> {
        if !path.is_file() {
            return invalid(format!("Company file {} not found", path.display()));
        }
        let pool = connect(path, false, false).await?;
        sqlx::migrate!("./migrations").run(&pool).await?;
        let users: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
            .fetch_one(&pool)
            .await?;
        Ok(Company {
            pool,
            path: path.to_path_buf(),
            user: None,
            security: users > 0,
        })
    }

    pub async fn close(self) {
        self.pool.close().await;
    }

    pub async fn info(&self) -> Result<CompanyInfo> {
        Ok(sqlx::query_as("SELECT name,mailing_name,address,state_code,country,gstin,pan,email,phone,fy_start,books_from,currency FROM company WHERE id=1")
            .fetch_one(&self.pool).await?)
    }

    pub async fn update_info(&self, mut info: CompanyInfo) -> Result<()> {
        self.require(Perm::ManageCompany)?;
        info.validate()?;
        let first_voucher: Option<String> = sqlx::query_scalar("SELECT MIN(date) FROM vouchers")
            .fetch_one(&self.pool)
            .await?;
        if let Some(d) = first_voucher {
            if info.books_from > d {
                return invalid(format!(
                    "Books cannot begin after the first voucher date {d}"
                ));
            }
        }
        sqlx::query("UPDATE company SET name=?,mailing_name=?,address=?,state_code=?,country=?,gstin=?,pan=?,email=?,phone=?,fy_start=?,books_from=?,currency=? WHERE id=1")
            .bind(&info.name).bind(&info.mailing_name).bind(&info.address).bind(&info.state_code)
            .bind(&info.country).bind(&info.gstin).bind(&info.pan).bind(&info.email).bind(&info.phone)
            .bind(&info.fy_start).bind(&info.books_from).bind(&info.currency)
            .execute(&self.pool).await?;
        self.audit("alter", "company", None, &info.name).await
    }

    pub(crate) async fn audit(
        &self,
        action: &str,
        entity: &str,
        id: Option<i64>,
        detail: &str,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO audit_log (action,entity,entity_id,detail,username) VALUES (?,?,?,?,?)",
        )
        .bind(action)
        .bind(entity)
        .bind(id)
        .bind(detail)
        .bind(self.username())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn audit_log(&self, limit: i64) -> Result<Vec<AuditEntry>> {
        self.require(Perm::AuditLog)?;
        Ok(sqlx::query_as(
            "SELECT id,at,action,entity,entity_id,detail,username FROM audit_log ORDER BY id DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await?)
    }
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct AuditEntry {
    pub id: i64,
    pub at: String,
    pub action: String,
    pub entity: String,
    pub entity_id: Option<i64>,
    pub detail: String,
    pub username: String,
}

/// Read a company file's summary without migrating or writing it.
pub async fn read_summary(path: &Path) -> Result<CompanySummary> {
    let pool = connect(path, false, true).await?;
    let row: (String, String) = sqlx::query_as("SELECT name, fy_start FROM company WHERE id=1")
        .fetch_one(&pool)
        .await?;
    pool.close().await;
    Ok(CompanySummary {
        path: path.display().to_string(),
        name: row.0,
        fy_start: row.1,
    })
}

/// All company files in `dir`. Unreadable files are skipped (and reported by name).
pub async fn list_companies(dir: &Path) -> Result<(Vec<CompanySummary>, Vec<String>)> {
    let mut ok = Vec::new();
    let mut bad = Vec::new();
    if !dir.is_dir() {
        return Ok((ok, bad));
    }
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        if p.extension().and_then(|x| x.to_str()) == Some(EXTENSION) {
            match read_summary(&p).await {
                Ok(s) => ok.push(s),
                Err(err) => bad.push(format!("{}: {err}", p.display())),
            }
        }
    }
    ok.sort_by_key(|a| a.name.to_lowercase());
    Ok((ok, bad))
}

/// A filesystem-safe, unique file path for a new company in `dir`.
pub fn new_company_path(dir: &Path, name: &str) -> PathBuf {
    let stem: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .take(40)
        .collect();
    let stem = if stem.trim_matches('_').is_empty() {
        "company".to_string()
    } else {
        stem
    };
    let mut p = dir.join(format!("{stem}.{EXTENSION}"));
    let mut n = 2;
    while p.exists() {
        p = dir.join(format!("{stem}_{n}.{EXTENSION}"));
        n += 1;
    }
    p
}
