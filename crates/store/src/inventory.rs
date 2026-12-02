//! Inventory masters (units, stock groups, godowns, stock items), stock movements,
//! valuation and inventory reports. Quantities are thousandths of a unit.
use crate::{check_date, invalid, Company, Error, Perm, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use techomato_engine::inventory::{self, Method, Move, Qty, Valuation};

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Unit {
    pub id: i64,
    pub symbol: String,
    pub name: String,
    pub decimals: i64,
    /// GSTN unit quantity code (e.g. NOS, KGS) for the HSN summary.
    pub uqc: String,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct NamedNode {
    pub id: i64,
    pub name: String,
    pub parent_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct StockItem {
    pub id: i64,
    pub name: String,
    pub group_id: Option<i64>,
    pub group_name: Option<String>,
    pub unit_id: i64,
    pub unit: String,
    pub unit_decimals: i64,
    pub hsn: String,
    pub gst_rate_bp: i64,
    pub valuation: String,
    pub reorder_level: i64,
    pub opening_qty: i64,
    pub opening_value: i64,
    pub tax_nature: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StockItemInput {
    pub id: Option<i64>,
    pub name: String,
    pub group_id: Option<i64>,
    pub unit_id: i64,
    #[serde(default)]
    pub hsn: String,
    #[serde(default)]
    pub gst_rate_bp: i64,
    #[serde(default = "avg")]
    pub valuation: String,
    #[serde(default)]
    pub reorder_level: i64,
    #[serde(default)]
    pub opening_qty: i64,
    #[serde(default)]
    pub opening_value: i64,
    #[serde(default = "taxable")]
    pub tax_nature: String,
}
fn taxable() -> String {
    "Taxable".into()
}
fn avg() -> String {
    "Avg".into()
}

/// One item line on a voucher.
/// Invoices: `qty` is positive (direction comes from the voucher type), `ledger_id` is the
/// sales/purchase ledger. Stock Journal: `qty` is signed (+ in / - out), no ledger.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StockLine {
    pub item_id: i64,
    #[serde(default = "main_location")]
    pub godown_id: i64,
    pub qty: i64,
    /// Paise per unit.
    pub rate: i64,
    #[serde(default)]
    pub ledger_id: Option<i64>,
    /// GST rate override; defaults to the item's rate.
    #[serde(default)]
    pub gst_rate_bp: Option<u32>,
}
fn main_location() -> i64 {
    1
}

#[derive(Debug, Clone, Serialize)]
pub struct StockSummaryRow {
    pub item_id: i64,
    pub name: String,
    pub group: String,
    pub unit: String,
    pub unit_decimals: i64,
    pub opening: Valuation,
    pub inward_qty: Qty,
    pub inward_value: i64,
    pub outward_qty: Qty,
    pub closing: Valuation,
    pub reorder_level: Qty,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct ItemVoucherRow {
    pub voucher_id: i64,
    pub date: String,
    pub voucher_type: String,
    pub number: String,
    pub party: String,
    pub godown: String,
    pub qty: i64,
    pub rate: i64,
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct GodownStock {
    pub godown_id: i64,
    pub godown: String,
    pub item_id: i64,
    pub item: String,
    pub unit: String,
    pub qty: i64,
}

fn day_before(d: &str) -> Result<String> {
    let date = chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d")
        .map_err(|_| Error::Invalid(format!("bad date {d}")))?;
    Ok(date
        .pred_opt()
        .unwrap_or(date)
        .format("%Y-%m-%d")
        .to_string())
}

impl Company {
    // ---- masters ----------------------------------------------------------------

    pub async fn units(&self) -> Result<Vec<Unit>> {
        self.require_login()?;
        Ok(
            sqlx::query_as("SELECT id, symbol, name, decimals, uqc FROM units ORDER BY symbol")
                .fetch_all(&self.pool)
                .await?,
        )
    }

    pub async fn save_unit(
        &self,
        id: Option<i64>,
        symbol: &str,
        name: &str,
        decimals: i64,
        uqc: &str,
    ) -> Result<i64> {
        self.require(Perm::Masters)?;
        let uqc = uqc.trim().to_ascii_uppercase();
        if !uqc.is_empty() && (uqc.len() != 3 || !uqc.bytes().all(|b| b.is_ascii_uppercase())) {
            return invalid("UQC is a 3-letter GSTN code such as NOS, KGS, PCS, MTR");
        }
        let symbol = symbol.trim();
        if symbol.is_empty() {
            return invalid("Unit symbol is required");
        }
        if !(0..=3).contains(&decimals) {
            return invalid("Decimal places must be 0 to 3");
        }
        let id = match id {
            Some(id) => {
                sqlx::query("UPDATE units SET symbol=?, name=?, decimals=?, uqc=? WHERE id=?")
                    .bind(symbol)
                    .bind(name.trim())
                    .bind(decimals)
                    .bind(&uqc)
                    .bind(id)
                    .execute(&self.pool)
                    .await
                    .map_err(|e| dup(e, "unit", symbol))?;
                id
            }
            None => sqlx::query("INSERT INTO units (symbol, name, decimals, uqc) VALUES (?,?,?,?)")
                .bind(symbol)
                .bind(name.trim())
                .bind(decimals)
                .bind(&uqc)
                .execute(&self.pool)
                .await
                .map_err(|e| dup(e, "unit", symbol))?
                .last_insert_rowid(),
        };
        self.audit("save", "unit", Some(id), symbol).await?;
        Ok(id)
    }

    pub async fn stock_groups(&self) -> Result<Vec<NamedNode>> {
        self.require_login()?;
        Ok(
            sqlx::query_as("SELECT id, name, parent_id FROM stock_groups ORDER BY name")
                .fetch_all(&self.pool)
                .await?,
        )
    }

    pub async fn godowns(&self) -> Result<Vec<NamedNode>> {
        self.require_login()?;
        Ok(
            sqlx::query_as("SELECT id, name, parent_id FROM godowns ORDER BY id")
                .fetch_all(&self.pool)
                .await?,
        )
    }

    /// Create/alter a stock group or godown (`table` is fixed by the caller, never user input).
    async fn save_node(
        &self,
        table: &'static str,
        kind: &str,
        id: Option<i64>,
        name: &str,
        parent: Option<i64>,
    ) -> Result<i64> {
        self.require(Perm::Masters)?;
        let name = name.trim();
        if name.is_empty() {
            return invalid(format!("{kind} name is required"));
        }
        if let (Some(id), Some(p)) = (id, parent) {
            // Walk up from the new parent: it must not reach the node itself.
            let nodes: Vec<NamedNode> =
                sqlx::query_as(&format!("SELECT id, name, parent_id FROM {table}"))
                    .fetch_all(&self.pool)
                    .await?;
            let mut cur = Some(p);
            while let Some(c) = cur {
                if c == id {
                    return invalid(format!("A {kind} cannot be placed under itself"));
                }
                cur = nodes.iter().find(|n| n.id == c).and_then(|n| n.parent_id);
            }
        }
        let id = match id {
            Some(id) => {
                sqlx::query(&format!(
                    "UPDATE {table} SET name=?, parent_id=? WHERE id=?"
                ))
                .bind(name)
                .bind(parent)
                .bind(id)
                .execute(&self.pool)
                .await
                .map_err(|e| dup(e, kind, name))?;
                id
            }
            None => sqlx::query(&format!(
                "INSERT INTO {table} (name, parent_id) VALUES (?,?)"
            ))
            .bind(name)
            .bind(parent)
            .execute(&self.pool)
            .await
            .map_err(|e| dup(e, kind, name))?
            .last_insert_rowid(),
        };
        self.audit("save", kind, Some(id), name).await?;
        Ok(id)
    }

    pub async fn save_stock_group(
        &self,
        id: Option<i64>,
        name: &str,
        parent: Option<i64>,
    ) -> Result<i64> {
        self.save_node("stock_groups", "stock group", id, name, parent)
            .await
    }

    pub async fn save_godown(
        &self,
        id: Option<i64>,
        name: &str,
        parent: Option<i64>,
    ) -> Result<i64> {
        self.save_node("godowns", "godown", id, name, parent).await
    }

    pub async fn stock_items(&self) -> Result<Vec<StockItem>> {
        self.require_login()?;
        Ok(sqlx::query_as(
            "SELECT i.id, i.name, i.group_id, g.name AS group_name, i.unit_id, u.symbol AS unit, u.decimals AS unit_decimals,
                    i.hsn, i.gst_rate_bp, i.valuation, i.reorder_level, i.opening_qty, i.opening_value, i.tax_nature
             FROM stock_items i JOIN units u ON u.id=i.unit_id LEFT JOIN stock_groups g ON g.id=i.group_id
             ORDER BY i.name",
        )
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn save_stock_item(&self, i: StockItemInput) -> Result<i64> {
        self.require(Perm::Masters)?;
        let name = i.name.trim();
        if name.is_empty() {
            return invalid("Stock item name is required");
        }
        if Method::parse(&i.valuation).is_none() {
            return invalid("Valuation must be Avg or FIFO");
        }
        techomato_engine::gst::validate_hsn(&i.hsn)?;
        if techomato_engine::gst::TaxNature::parse(&i.tax_nature).is_none() {
            return invalid("Unknown GST nature");
        }
        if !(0..=10_000).contains(&i.gst_rate_bp) || i.reorder_level < 0 {
            return invalid("Invalid GST rate or reorder level");
        }
        if i.opening_qty < 0 || i.opening_value < 0 || (i.opening_qty == 0 && i.opening_value != 0)
        {
            return invalid("Opening stock needs a positive quantity for its value");
        }
        let id = match i.id {
            Some(id) => {
                sqlx::query("UPDATE stock_items SET name=?,group_id=?,unit_id=?,hsn=?,gst_rate_bp=?,valuation=?,reorder_level=?,opening_qty=?,opening_value=?,tax_nature=? WHERE id=?")
                    .bind(name).bind(i.group_id).bind(i.unit_id).bind(i.hsn.trim()).bind(i.gst_rate_bp).bind(&i.valuation)
                    .bind(i.reorder_level).bind(i.opening_qty).bind(i.opening_value).bind(&i.tax_nature).bind(id)
                    .execute(&self.pool).await.map_err(|e| dup(e, "stock item", name))?;
                id
            }
            None => sqlx::query("INSERT INTO stock_items (name,group_id,unit_id,hsn,gst_rate_bp,valuation,reorder_level,opening_qty,opening_value,tax_nature) VALUES (?,?,?,?,?,?,?,?,?,?)")
                .bind(name).bind(i.group_id).bind(i.unit_id).bind(i.hsn.trim()).bind(i.gst_rate_bp).bind(&i.valuation)
                .bind(i.reorder_level).bind(i.opening_qty).bind(i.opening_value).bind(&i.tax_nature)
                .execute(&self.pool).await.map_err(|e| dup(e, "stock item", name))?
                .last_insert_rowid(),
        };
        self.audit(
            "save",
            "stock item",
            Some(id),
            &format!("{name} opening {} / {}", i.opening_qty, i.opening_value),
        )
        .await?;
        Ok(id)
    }

    pub async fn delete_stock_item(&self, id: i64) -> Result<()> {
        self.require(Perm::Masters)?;
        let used: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM inventory_lines WHERE item_id=?")
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
        if used > 0 {
            return invalid("Stock item has transactions and cannot be deleted");
        }
        sqlx::query("DELETE FROM stock_items WHERE id=?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        self.audit("delete", "stock item", Some(id), "").await
    }

    // ---- movements & valuation -------------------------------------------------

    /// Net movement per (voucher, item) up to `as_of`. Transfers within a voucher net out;
    /// inward value is the value of the voucher's inward lines.
    async fn moves(&self, as_of: &str) -> Result<HashMap<i64, Vec<Move>>> {
        let rows: Vec<(i64, String, i64, i64)> = sqlx::query_as(
            "SELECT il.item_id, v.date, SUM(il.qty), SUM(CASE WHEN il.qty>0 THEN il.amount ELSE 0 END)
             FROM inventory_lines il JOIN vouchers v ON v.id=il.voucher_id AND v.cancelled=0
             WHERE v.date <= ? GROUP BY v.id, il.item_id HAVING SUM(il.qty) <> 0",
        )
        .bind(as_of)
        .fetch_all(&self.pool)
        .await?;
        let mut map: HashMap<i64, Vec<Move>> = HashMap::new();
        for (item, date, qty, value) in rows {
            map.entry(item).or_default().push(Move { date, qty, value });
        }
        Ok(map)
    }

    /// Quantity and value of every item as at `as_of` (inclusive).
    pub(crate) async fn valuations(&self, as_of: &str) -> Result<HashMap<i64, Valuation>> {
        let items = self.stock_items().await?;
        let moves = self.moves(as_of).await?;
        let empty = Vec::new();
        Ok(items
            .iter()
            .map(|i| {
                let method = Method::parse(&i.valuation).unwrap_or(Method::Avg);
                (
                    i.id,
                    inventory::value(
                        i.opening_qty,
                        i.opening_value,
                        moves.get(&i.id).unwrap_or(&empty),
                        method,
                    ),
                )
            })
            .collect())
    }

    /// Total stock value as at `as_of`; pass the day before books beginning for opening stock.
    pub(crate) async fn stock_total(&self, as_of: &str) -> Result<i64> {
        Ok(self
            .valuations(as_of)
            .await?
            .values()
            .map(|v| v.value)
            .sum())
    }

    /// Stock values for the P&L of [from, to] and the Balance Sheet as at `to`.
    pub(crate) async fn stock_for_period(&self, from: &str, to: &str) -> Result<(i64, i64, i64)> {
        let books_from = self.info().await?.books_from;
        let opening_books = self.stock_total(&day_before(&books_from)?).await?;
        let opening_period = if from <= books_from.as_str() {
            opening_books
        } else {
            self.stock_total(&day_before(from)?).await?
        };
        Ok((opening_books, opening_period, self.stock_total(to).await?))
    }

    /// Stock of one item in one godown at `as_of`, excluding one voucher.
    pub(crate) async fn available(
        &self,
        item_id: i64,
        godown_id: i64,
        as_of: &str,
        exclude: Option<i64>,
    ) -> Result<Qty> {
        let opening: i64 = if godown_id == 1 {
            sqlx::query_scalar("SELECT opening_qty FROM stock_items WHERE id=?")
                .bind(item_id)
                .fetch_optional(&self.pool)
                .await?
                .unwrap_or(0)
        } else {
            0
        };
        let moved: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(il.qty),0) FROM inventory_lines il JOIN vouchers v ON v.id=il.voucher_id AND v.cancelled=0
             WHERE il.item_id=? AND il.godown_id=? AND v.date<=? AND (? IS NULL OR v.id<>?)",
        )
        .bind(item_id).bind(godown_id).bind(as_of).bind(exclude).bind(exclude)
        .fetch_one(&self.pool)
        .await?;
        Ok(opening + moved)
    }

    // ---- reports ------------------------------------------------------------------

    pub async fn stock_summary(&self, from: &str, to: &str) -> Result<Vec<StockSummaryRow>> {
        self.require(Perm::Reports)?;
        check_date(from)?;
        check_date(to)?;
        let items = self.stock_items().await?;
        let opening = self.valuations(&day_before(from)?).await?;
        let closing = self.valuations(to).await?;
        let period: Vec<(i64, i64, i64, i64)> = sqlx::query_as(
            // Net each item within a voucher first, so godown transfers (same item out and
            // in) don't inflate inward/outward totals; the Godown Summary shows locations.
            "SELECT item_id,
                    COALESCE(SUM(CASE WHEN q>0 THEN q END),0),
                    COALESCE(SUM(CASE WHEN q>0 THEN val END),0),
                    COALESCE(SUM(CASE WHEN q<0 THEN -q END),0)
             FROM (SELECT il.item_id, SUM(il.qty) AS q, SUM(CASE WHEN il.qty>0 THEN il.amount ELSE 0 END) AS val
                   FROM inventory_lines il JOIN vouchers v ON v.id=il.voucher_id AND v.cancelled=0
                   WHERE v.date BETWEEN ? AND ? GROUP BY v.id, il.item_id)
             GROUP BY item_id",
        )
        .bind(from)
        .bind(to)
        .fetch_all(&self.pool)
        .await?;
        Ok(items
            .into_iter()
            .map(|i| {
                let p = period
                    .iter()
                    .find(|p| p.0 == i.id)
                    .copied()
                    .unwrap_or((i.id, 0, 0, 0));
                StockSummaryRow {
                    item_id: i.id,
                    group: i.group_name.unwrap_or_default(),
                    unit: i.unit,
                    unit_decimals: i.unit_decimals,
                    opening: opening.get(&i.id).copied().unwrap_or_default(),
                    inward_qty: p.1,
                    inward_value: p.2,
                    outward_qty: p.3,
                    closing: closing.get(&i.id).copied().unwrap_or_default(),
                    reorder_level: i.reorder_level,
                    name: i.name,
                }
            })
            .collect())
    }

    /// Movements of one item (stock item vouchers).
    pub async fn item_vouchers(
        &self,
        item_id: i64,
        from: &str,
        to: &str,
    ) -> Result<Vec<ItemVoucherRow>> {
        self.require(Perm::Reports)?;
        Ok(sqlx::query_as(
            "SELECT v.id AS voucher_id, v.date, t.name AS voucher_type, v.number, COALESCE(p.name,'') AS party,
                    g.name AS godown, il.qty, il.rate, il.amount
             FROM inventory_lines il JOIN vouchers v ON v.id=il.voucher_id AND v.cancelled=0
             JOIN voucher_types t ON t.id=v.voucher_type_id JOIN godowns g ON g.id=il.godown_id
             LEFT JOIN ledgers p ON p.id=v.party_ledger_id
             WHERE il.item_id=? AND v.date BETWEEN ? AND ? ORDER BY v.date, v.id, il.line_no",
        )
        .bind(item_id).bind(from).bind(to)
        .fetch_all(&self.pool)
        .await?)
    }

    /// Quantity of each item in each godown as at `as_of` (non-zero only).
    pub async fn godown_summary(&self, as_of: &str) -> Result<Vec<GodownStock>> {
        self.require(Perm::Reports)?;
        check_date(as_of)?;
        Ok(sqlx::query_as(
            "SELECT g.id AS godown_id, g.name AS godown, i.id AS item_id, i.name AS item, u.symbol AS unit,
                    (CASE WHEN g.id=1 THEN i.opening_qty ELSE 0 END) + COALESCE((
                        SELECT SUM(il.qty) FROM inventory_lines il JOIN vouchers v ON v.id=il.voucher_id AND v.cancelled=0
                        WHERE il.item_id=i.id AND il.godown_id=g.id AND v.date<=?),0) AS qty
             FROM godowns g CROSS JOIN stock_items i JOIN units u ON u.id=i.unit_id
             WHERE qty <> 0 ORDER BY g.name, i.name",
        )
        .bind(as_of)
        .fetch_all(&self.pool)
        .await?)
    }
}

fn dup(e: sqlx::Error, kind: &str, name: &str) -> Error {
    match &e {
        sqlx::Error::Database(d) if d.message().contains("UNIQUE") => {
            Error::Invalid(format!("A {kind} named '{name}' already exists"))
        }
        _ => e.into(),
    }
}
