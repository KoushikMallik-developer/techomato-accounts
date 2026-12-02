//! Accounting masters: groups, ledgers, voucher types.
use crate::{invalid, Company, Perm, Result, CASH_BANK_GROUPS};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use techomato_engine::gst;
use techomato_engine::statements::{self, Nature};

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Group {
    pub id: i64,
    pub name: String,
    pub parent_id: Option<i64>,
    pub nature: String,
    pub affects_gross_profit: bool,
    pub reserved: bool,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Ledger {
    pub id: i64,
    pub name: String,
    pub alias: String,
    pub group_id: i64,
    pub group_name: String,
    pub opening: i64,
    pub gstin: String,
    pub state_code: String,
    pub tax_type: Option<String>,
    pub address: String,
    pub bill_wise: bool,
    pub credit_days: i64,
    /// GST nature of supplies booked to this ledger (sales/purchase ledgers).
    pub tax_nature: String,
    /// Foreign currency of this ledger; None = company base currency.
    pub currency_id: Option<i64>,
    /// Purchases booked here get no input tax credit (Section 17(5)).
    pub itc_blocked: bool,
    /// "Taxable" | "Exempt" | "Common": what the inputs bought on this ledger are used for (Rule 42).
    pub itc_use: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LedgerInput {
    pub id: Option<i64>,
    pub name: String,
    #[serde(default)]
    pub alias: String,
    pub group_id: i64,
    #[serde(default)]
    pub opening: i64,
    #[serde(default)]
    pub gstin: String,
    #[serde(default)]
    pub state_code: String,
    pub tax_type: Option<String>,
    #[serde(default)]
    pub address: String,
    /// None = default (on for Sundry Debtors/Creditors).
    #[serde(default)]
    pub bill_wise: Option<bool>,
    #[serde(default)]
    pub credit_days: i64,
    #[serde(default = "taxable")]
    pub tax_nature: String,
    #[serde(default)]
    pub currency_id: Option<i64>,
    #[serde(default)]
    pub itc_blocked: bool,
    #[serde(default = "taxable")]
    pub itc_use: String,
}
fn taxable() -> String {
    "Taxable".into()
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct VoucherType {
    pub id: i64,
    pub name: String,
    pub base_type: String,
    pub prefix: String,
    pub suffix: String,
    pub next_number: i64,
}

pub(crate) fn to_engine_groups(groups: &[Group]) -> Vec<statements::Group> {
    groups
        .iter()
        .map(|g| statements::Group {
            id: g.id,
            parent_id: g.parent_id,
            name: g.name.clone(),
            nature: Nature::parse(&g.nature).expect("nature constrained by schema"),
            affects_gross_profit: g.affects_gross_profit,
        })
        .collect()
}

/// Ids of `roots` and all their descendant groups.
pub(crate) fn descendants(groups: &[Group], roots: &[&str]) -> HashSet<i64> {
    let mut set: HashSet<i64> = groups
        .iter()
        .filter(|g| roots.iter().any(|r| r.eq_ignore_ascii_case(&g.name)))
        .map(|g| g.id)
        .collect();
    loop {
        let before = set.len();
        for g in groups {
            if g.parent_id.map(|p| set.contains(&p)).unwrap_or(false) {
                set.insert(g.id);
            }
        }
        if set.len() == before {
            return set;
        }
    }
}

pub(crate) const PARTY_GROUPS: [&str; 2] = ["Sundry Debtors", "Sundry Creditors"];

impl Company {
    pub async fn groups(&self) -> Result<Vec<Group>> {
        self.require_login()?;
        Ok(sqlx::query_as("SELECT id,name,parent_id,nature,affects_gross_profit,reserved FROM account_groups ORDER BY name")
            .fetch_all(&self.pool).await?)
    }

    /// Create (id None) or alter a group. Nature and gross-profit flag inherit from the parent.
    pub async fn save_group(&self, id: Option<i64>, name: &str, parent_id: i64) -> Result<i64> {
        self.require(Perm::Masters)?;
        let name = name.trim();
        if name.is_empty() {
            return invalid("Group name is required");
        }
        let groups = self.groups().await?;
        let parent = groups
            .iter()
            .find(|g| g.id == parent_id)
            .ok_or_else(|| crate::Error::Invalid("Parent group not found".into()))?;
        if let Some(id) = id {
            let g = groups
                .iter()
                .find(|g| g.id == id)
                .ok_or_else(|| crate::Error::Invalid("Group not found".into()))?;
            if g.reserved && (g.parent_id != Some(parent_id) || g.name != name) {
                return invalid("Predefined groups cannot be renamed or moved");
            }
            if descendants(&groups, &[&g.name]).contains(&parent_id) {
                return invalid("A group cannot be placed under itself or its sub-groups");
            }
            sqlx::query("UPDATE account_groups SET name=?, parent_id=?, nature=?, affects_gross_profit=? WHERE id=?")
                .bind(name).bind(parent_id).bind(&parent.nature).bind(parent.affects_gross_profit).bind(id)
                .execute(&self.pool).await?;
            self.audit("alter", "group", Some(id), name).await?;
            Ok(id)
        } else {
            let id = sqlx::query("INSERT INTO account_groups (name,parent_id,nature,affects_gross_profit) VALUES (?,?,?,?)")
                .bind(name).bind(parent_id).bind(&parent.nature).bind(parent.affects_gross_profit)
                .execute(&self.pool).await
                .map_err(|e| unique_msg(e, "group", name))?
                .last_insert_rowid();
            self.audit("create", "group", Some(id), name).await?;
            Ok(id)
        }
    }

    pub async fn delete_group(&self, id: i64) -> Result<()> {
        self.require(Perm::Masters)?;
        let (reserved, children, ledgers): (bool, i64, i64) = sqlx::query_as(
            "SELECT reserved, (SELECT COUNT(*) FROM account_groups WHERE parent_id=g.id), (SELECT COUNT(*) FROM ledgers WHERE group_id=g.id) FROM account_groups g WHERE id=?",
        ).bind(id).fetch_one(&self.pool).await?;
        if reserved {
            return invalid("Predefined groups cannot be deleted");
        }
        if children + ledgers > 0 {
            return invalid("Group has sub-groups or ledgers and cannot be deleted");
        }
        sqlx::query("DELETE FROM account_groups WHERE id=?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        self.audit("delete", "group", Some(id), "").await
    }

    pub async fn ledgers(&self) -> Result<Vec<Ledger>> {
        self.require_login()?;
        Ok(sqlx::query_as(
            "SELECT l.id,l.name,l.alias,l.group_id,g.name AS group_name,l.opening,l.gstin,l.state_code,l.tax_type,l.address,l.bill_wise,l.credit_days,l.tax_nature,l.currency_id,l.itc_blocked,l.itc_use
             FROM ledgers l JOIN account_groups g ON g.id=l.group_id ORDER BY l.name",
        ).fetch_all(&self.pool).await?)
    }

    pub async fn save_ledger(&self, mut l: LedgerInput) -> Result<i64> {
        self.require(Perm::Masters)?;
        if techomato_engine::gst::TaxNature::parse(&l.tax_nature).is_none() {
            return invalid("Unknown GST nature");
        }
        if !matches!(l.itc_use.as_str(), "Taxable" | "Exempt" | "Common") {
            return invalid("Unknown ITC use; choose Taxable, Exempt or Common");
        }
        if l.credit_days < 0 {
            return invalid("Credit period cannot be negative");
        }
        l.name = l.name.trim().to_string();
        if l.name.is_empty() {
            return invalid("Ledger name is required");
        }
        l.gstin = l.gstin.trim().to_ascii_uppercase();
        if !l.gstin.is_empty() {
            gst::validate_gstin(&l.gstin)?;
            if l.state_code.is_empty() {
                l.state_code = l.gstin[..2].to_string();
            } else if l.state_code != l.gstin[..2] {
                return invalid("Ledger state does not match the GSTIN state code");
            }
        }
        if !l.state_code.is_empty() && gst::state_name(&l.state_code).is_none() {
            return invalid("Unknown state code");
        }
        let groups = self.groups().await?;
        if !groups.iter().any(|g| g.id == l.group_id) {
            return invalid("Group not found");
        }
        if l.tax_type.is_some() && !descendants(&groups, &["Duties & Taxes"]).contains(&l.group_id)
        {
            return invalid("Only ledgers under Duties & Taxes can have a GST tax type");
        }
        if let Some(c) = l.currency_id {
            let known: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM currencies WHERE id=?")
                .bind(c)
                .fetch_one(&self.pool)
                .await?;
            if known == 0 {
                return invalid("Currency not found");
            }
            if l.opening != 0 {
                return invalid("A foreign-currency ledger cannot carry an opening balance in this version; enter it as a voucher in the foreign currency");
            }
        }
        if let Some(id) = l.id {
            let old: Option<i64> = sqlx::query_scalar("SELECT currency_id FROM ledgers WHERE id=?")
                .bind(id)
                .fetch_one(&self.pool)
                .await?;
            let used: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM journal_lines WHERE ledger_id=?")
                    .bind(id)
                    .fetch_one(&self.pool)
                    .await?;
            if old != l.currency_id && used > 0 {
                return invalid("The currency of a ledger with transactions cannot be changed");
            }
        }
        let bill_wise = l
            .bill_wise
            .unwrap_or_else(|| descendants(&groups, &PARTY_GROUPS).contains(&l.group_id));
        let id = if let Some(id) = l.id {
            sqlx::query("UPDATE ledgers SET name=?,alias=?,group_id=?,opening=?,gstin=?,state_code=?,tax_type=?,address=?,bill_wise=?,credit_days=?,tax_nature=?,currency_id=?,itc_blocked=?,itc_use=? WHERE id=?")
                .bind(&l.name).bind(&l.alias).bind(l.group_id).bind(l.opening).bind(&l.gstin)
                .bind(&l.state_code).bind(&l.tax_type).bind(&l.address).bind(bill_wise).bind(l.credit_days).bind(&l.tax_nature).bind(l.currency_id).bind(l.itc_blocked).bind(&l.itc_use).bind(id)
                .execute(&self.pool).await.map_err(|e| unique_msg(e, "ledger", &l.name))?;
            self.audit(
                "alter",
                "ledger",
                Some(id),
                &format!("{} opening={}", l.name, l.opening),
            )
            .await?;
            id
        } else {
            let id = sqlx::query("INSERT INTO ledgers (name,alias,group_id,opening,gstin,state_code,tax_type,address,bill_wise,credit_days,tax_nature,currency_id,itc_blocked,itc_use) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)")
                .bind(&l.name).bind(&l.alias).bind(l.group_id).bind(l.opening).bind(&l.gstin)
                .bind(&l.state_code).bind(&l.tax_type).bind(&l.address).bind(bill_wise).bind(l.credit_days).bind(&l.tax_nature).bind(l.currency_id).bind(l.itc_blocked).bind(&l.itc_use)
                .execute(&self.pool).await.map_err(|e| unique_msg(e, "ledger", &l.name))?
                .last_insert_rowid();
            self.audit("create", "ledger", Some(id), &l.name).await?;
            id
        };
        Ok(id)
    }

    /// Ledgers with posted entries can never be deleted (history must stay intact).
    pub async fn delete_ledger(&self, id: i64) -> Result<()> {
        self.require(Perm::Masters)?;
        let used: i64 = sqlx::query_scalar(
            "SELECT (SELECT COUNT(*) FROM journal_lines WHERE ledger_id=?1) + (SELECT COUNT(*) FROM vouchers WHERE party_ledger_id=?1) + (SELECT COUNT(*) FROM gst_lines WHERE ledger_id=?1)",
        ).bind(id).fetch_one(&self.pool).await?;
        if used > 0 {
            return invalid("Ledger has transactions and cannot be deleted");
        }
        sqlx::query("DELETE FROM ledgers WHERE id=?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        self.audit("delete", "ledger", Some(id), "").await
    }

    pub async fn voucher_types(&self) -> Result<Vec<VoucherType>> {
        self.require_login()?;
        Ok(sqlx::query_as(
            "SELECT id,name,base_type,prefix,suffix,next_number FROM voucher_types ORDER BY id",
        )
        .fetch_all(&self.pool)
        .await?)
    }

    /// Create a voucher type under one of the built-in base types, or alter the numbering of an existing one.
    /// Built-in (reserved) types keep their name and base type; their prefix, suffix and next number can change.
    pub async fn save_voucher_type(&self, id: Option<i64>, name: &str, base_type: &str, prefix: &str, suffix: &str, next_number: i64) -> Result<i64> {
        self.require(Perm::Masters)?;
        const BASES: [&str; 10] = ["Contra", "Payment", "Receipt", "Journal", "Sales", "Purchase", "Credit Note", "Debit Note", "Memorandum", "Stock Journal"];
        let name = name.trim();
        if name.is_empty() {
            return invalid("Voucher type name is required");
        }
        if next_number < 1 {
            return invalid("Next voucher number must be 1 or more");
        }
        if prefix.len() > 10 || suffix.len() > 10 {
            return invalid("Prefix and suffix can be at most 10 characters");
        }
        match id {
            None => {
                if !BASES.contains(&base_type) {
                    return invalid("Choose the type of voucher this is based on");
                }
                let r = sqlx::query("INSERT INTO voucher_types(name,base_type,prefix,suffix,next_number,reserved) VALUES (?,?,?,?,?,0)")
                    .bind(name).bind(base_type).bind(prefix).bind(suffix).bind(next_number)
                    .execute(&self.pool).await.map_err(|e| unique_msg(e, "voucher type", name))?;
                let id = r.last_insert_rowid();
                self.audit("create", "voucher_type", Some(id), name).await?;
                Ok(id)
            }
            Some(id) => {
                let reserved: Option<i64> = sqlx::query_scalar("SELECT reserved FROM voucher_types WHERE id=?").bind(id).fetch_optional(&self.pool).await?;
                let Some(reserved) = reserved else { return invalid("Voucher type not found") };
                let sql = if reserved == 1 {
                    "UPDATE voucher_types SET prefix=?2,suffix=?3,next_number=?4 WHERE id=?1"
                } else {
                    "UPDATE voucher_types SET name=?5,prefix=?2,suffix=?3,next_number=?4 WHERE id=?1"
                };
                sqlx::query(sql).bind(id).bind(prefix).bind(suffix).bind(next_number).bind(name)
                    .execute(&self.pool).await.map_err(|e| unique_msg(e, "voucher type", name))?;
                self.audit("update", "voucher_type", Some(id), name).await?;
                Ok(id)
            }
        }
    }

    pub(crate) async fn cash_bank_ledgers(&self) -> Result<HashSet<i64>> {
        let groups = descendants(&self.groups().await?, &CASH_BANK_GROUPS);
        Ok(self
            .ledgers()
            .await?
            .into_iter()
            .filter(|l| groups.contains(&l.group_id))
            .map(|l| l.id)
            .collect())
    }
}

fn unique_msg(e: sqlx::Error, kind: &str, name: &str) -> crate::Error {
    match &e {
        sqlx::Error::Database(d) if d.message().contains("UNIQUE") => {
            crate::Error::Invalid(format!("A {kind} named '{name}' already exists"))
        }
        _ => e.into(),
    }
}
