//! Canonical migration model. Amounts are paise in Techomato sign (+ Debit / - Credit).
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SourceData {
    pub source: String,
    pub groups: Vec<SrcGroup>,
    pub ledgers: Vec<SrcLedger>,
    pub vouchers: Vec<SrcVoucher>,
    #[serde(default)]
    pub units: Vec<SrcUnit>,
    #[serde(default)]
    pub stock_groups: Vec<SrcNode>,
    #[serde(default)]
    pub godowns: Vec<SrcNode>,
    #[serde(default)]
    pub stock_items: Vec<SrcItem>,
    /// Tags/objects seen but not imported (e.g. STOCKITEM), with counts.
    pub unsupported: Vec<(String, usize)>,
    pub warnings: Vec<String>,
}

impl SourceData {
    /// Combine several export files (e.g. masters + vouchers) into one source.
    /// Exhaustive destructuring: adding a field to SourceData fails to compile here
    /// until the merge handles it.
    pub fn merge(&mut self, other: SourceData) {
        let SourceData {
            source,
            groups,
            ledgers,
            vouchers,
            units,
            stock_groups,
            godowns,
            stock_items,
            unsupported,
            warnings,
        } = other;
        if self.source.is_empty() {
            self.source = source;
        } else if !source.is_empty() {
            self.source = format!("{}; {source}", self.source);
        }
        self.groups.extend(groups);
        self.ledgers.extend(ledgers);
        self.vouchers.extend(vouchers);
        self.units.extend(units);
        self.stock_groups.extend(stock_groups);
        self.godowns.extend(godowns);
        self.stock_items.extend(stock_items);
        self.warnings.extend(warnings);
        for (k, n) in unsupported {
            match self.unsupported.iter_mut().find(|(x, _)| *x == k) {
                Some(e) => e.1 += n,
                None => self.unsupported.push((k, n)),
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SrcGroup {
    pub name: String,
    /// None = primary group.
    pub parent: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SrcLedger {
    pub name: String,
    pub parent: String,
    pub opening: i64,
    /// Closing balance reported by the source, used for reconciliation when present.
    pub closing: Option<i64>,
    pub gstin: Option<String>,
    pub state: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SrcVoucher {
    pub voucher_type: String,
    /// YYYY-MM-DD
    pub date: String,
    pub number: String,
    pub narration: String,
    pub party: Option<String>,
    pub lines: Vec<(String, i64)>,
    /// Bill-wise allocations of ledger lines.
    #[serde(default)]
    pub bills: Vec<SrcBill>,
    /// Item lines (inventory entries).
    #[serde(default)]
    pub stock: Vec<SrcStock>,
    pub cancelled: bool,
    pub optional: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SrcBill {
    /// Index into `SrcVoucher::lines`.
    pub line: usize,
    /// Tally bill type text: "New Ref", "Agst Ref", "Advance", "On Account".
    pub ref_type: String,
    pub name: String,
    pub amount: i64,
    pub due_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SrcUnit {
    pub symbol: String,
    pub name: String,
    pub decimals: i64,
    /// GSTN unit code, e.g. NOS.
    pub uqc: String,
    /// Compound units (e.g. "Box of 10 Nos") are not supported yet.
    pub compound: bool,
}

/// Stock group or godown.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SrcNode {
    pub name: String,
    /// None = primary.
    pub parent: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SrcItem {
    pub name: String,
    pub group: Option<String>,
    pub unit: String,
    pub hsn: String,
    /// IGST rate in basis points, when the export carries GST details.
    pub gst_rate_bp: Option<i64>,
    /// Tally costing method text, e.g. "Avg. Cost", "FIFO".
    pub costing: String,
    /// Thousandths of a unit / paise.
    pub opening_qty: i64,
    pub opening_value: i64,
    pub closing_qty: Option<i64>,
    pub closing_value: Option<i64>,
}

/// One item line of a voucher. `qty` is signed: + inward, - outward.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SrcStock {
    pub item: String,
    pub godown: Option<String>,
    pub qty: i64,
    /// Paise per unit.
    pub rate: i64,
    /// Positive line value in paise.
    pub amount: i64,
    /// Sales/purchase ledger the item is booked to (from accounting allocations).
    pub ledger: Option<String>,
}
