//! Voucher posting, alteration and cancellation. Every change is audited with the
//! prior state; posted vouchers are never deleted.
use crate::costing::CostAlloc;
use crate::currency::LineForex;
use crate::inventory::StockLine;
use crate::{check_date, invalid, Company, Error, Perm, Result};
use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, Transaction};
use techomato_engine::bills::{self, Allocation, RefType};
use techomato_engine::gst::{SupplyKind, TaxNature, TaxSplit};
use techomato_engine::inventory::{format_qty, line_amount, Qty};
use techomato_engine::voucher::{self, BaseType, DutyLedgers, InvoiceItem, Line};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoiceInput {
    pub party_ledger_id: i64,
    pub items: Vec<InvoiceItem>,
    /// GST state code; defaults to the party's state ("96" for exports).
    #[serde(default)]
    pub place_of_supply: String,
    /// Tax payable by the recipient (reverse charge).
    #[serde(default)]
    pub reverse_charge: bool,
    /// Regular / ExportWithTax / ExportLut / SezWithTax / SezLut.
    #[serde(default = "regular")]
    pub supply_kind: String,
}
fn regular() -> String {
    "Regular".into()
}

/// How the money moved on a bank voucher (Tally's Bank Allocations).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BankDetail {
    pub txn_type: String,
    #[serde(default)]
    pub inst_no: String,
    pub inst_date: Option<String>,
    #[serde(default)]
    pub bank_name: String,
}

/// Dispatch Details of an invoice; every field is free text of at most 60 characters.
#[derive(Debug, Clone, Default, Serialize, Deserialize, sqlx::FromRow)]
pub struct Dispatch {
    #[serde(default)]
    pub delivery_note: String,
    #[serde(default)]
    pub dispatch_doc: String,
    #[serde(default)]
    pub dispatch_through: String,
    #[serde(default)]
    pub destination: String,
    #[serde(default)]
    pub vehicle_no: String,
    #[serde(default)]
    pub order_no: String,
    #[serde(default)]
    pub terms: String,
}

pub const TXN_TYPES: [&str; 5] = ["Cheque", "e-Fund Transfer", "Card/ATM", "Cash", "Others"];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VoucherExtra {
    /// Optional vouchers are kept but do not touch the books.
    #[serde(default)]
    pub optional: bool,
    #[serde(default)]
    pub post_dated: bool,
    pub bank: Option<BankDetail>,
    pub dispatch: Option<Dispatch>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoucherInput {
    pub id: Option<i64>,
    pub voucher_type_id: i64,
    /// Empty = automatic numbering.
    #[serde(default)]
    pub number: String,
    pub date: String,
    #[serde(default)]
    pub reference: String,
    #[serde(default)]
    pub narration: String,
    #[serde(default)]
    pub extra: VoucherExtra,
    #[serde(default)]
    pub lines: Vec<Line>,
    pub invoice: Option<InvoiceInput>,
    /// Bill-wise details per line index. Bill-wise ledger lines without details default to
    /// a New Ref (invoice party line) or On Account.
    #[serde(default)]
    pub bills: Vec<LineBills>,
    /// Item lines: item invoices (positive qty, with sales/purchase ledger) or Stock Journal (signed qty).
    #[serde(default)]
    pub stock: Vec<StockLine>,
    /// Cost-centre splits of profit-and-loss lines (plain vouchers only).
    #[serde(default)]
    pub cost: Vec<CostAlloc>,
    /// Foreign amount and rate per line on a foreign-currency ledger (plain vouchers only).
    #[serde(default)]
    pub forex: Vec<LineForex>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LineBills {
    pub line: usize,
    pub allocations: Vec<Allocation>,
}

/// Name of the bill that represents a bill-wise ledger's opening balance.
pub const OPENING_BILL: &str = "Opening Balance";

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct GstLine {
    pub ledger_id: i64,
    pub taxable: i64,
    pub rate_bp: i64,
    pub cess_bp: i64,
    pub cgst: i64,
    pub sgst: i64,
    pub igst: i64,
    pub cess: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct VoucherDetail {
    pub id: i64,
    pub voucher_type_id: i64,
    pub voucher_type: String,
    pub base_type: String,
    pub number: String,
    pub date: String,
    pub reference: String,
    pub narration: String,
    pub party_ledger_id: Option<i64>,
    pub place_of_supply: String,
    pub is_invoice: bool,
    pub reverse_charge: bool,
    pub supply_kind: String,
    pub cancelled: bool,
    pub extra: VoucherExtra,
    pub lines: Vec<Line>,
    pub gst: Vec<GstLine>,
    pub bills: Vec<LineBills>,
    /// Same convention as `VoucherInput::stock`.
    pub stock: Vec<StockLine>,
    pub cost: Vec<CostAlloc>,
    pub forex: Vec<LineForex>,
}

/// voucher_type_id, type name, base type, number, date, reference, narration, party, pos, is_invoice, cancelled, reverse_charge, supply_kind
type VoucherRow = (
    i64,
    String,
    String,
    String,
    String,
    String,
    String,
    Option<i64>,
    String,
    bool,
    bool,
    bool,
    String,
    bool,
    bool,
);

struct Prepared {
    lines: Vec<Line>,
    gst: Vec<(InvoiceItem, TaxSplit)>,
    /// (stock item, qty) behind each GST line, for the HSN summary.
    gst_items: Vec<Option<(i64, Qty)>>,
    /// GST nature of each GST line.
    gst_natures: Vec<TaxNature>,
    reverse_charge: bool,
    supply_kind: SupplyKind,
    party: Option<i64>,
    pos: String,
    bills: Vec<LineBills>,
    /// Item lines with signed quantity and computed amount.
    stock: Vec<(StockLine, Qty, i64)>,
}

impl Company {
    async fn prepare(&self, base: BaseType, v: &VoucherInput, number: &str) -> Result<Prepared> {
        let mut p = self.prepare_lines(base, v).await?;
        p.bills = self.prepare_bills(v, &p.lines, number).await?;
        Ok(p)
    }

    /// Validate bill-wise details for every line on a bill-wise ledger.
    async fn prepare_bills(
        &self,
        v: &VoucherInput,
        lines: &[Line],
        number: &str,
    ) -> Result<Vec<LineBills>> {
        let ledgers = self.ledgers().await?;
        let mut out = Vec::new();
        for (i, l) in lines.iter().enumerate() {
            let Some(led) = ledgers.iter().find(|x| x.id == l.ledger_id && x.bill_wise) else {
                if v.bills.iter().any(|b| b.line == i) {
                    return invalid("Bill-wise details given for a ledger that is not bill-wise");
                }
                continue;
            };
            let allocations = match v.bills.iter().find(|b| b.line == i) {
                Some(b) => b.allocations.clone(),
                None if v.invoice.is_some() && i == 0 => {
                    let due = chrono::NaiveDate::parse_from_str(&v.date, "%Y-%m-%d")
                        .ok()
                        .and_then(|d| d.checked_add_days(chrono::Days::new(led.credit_days as u64)))
                        .map(|d| d.format("%Y-%m-%d").to_string());
                    vec![Allocation {
                        ref_type: RefType::New,
                        name: number.to_string(),
                        amount: l.amount,
                        due_date: due,
                    }]
                }
                None => vec![Allocation {
                    ref_type: RefType::OnAccount,
                    name: String::new(),
                    amount: l.amount,
                    due_date: None,
                }],
            };
            bills::validate(l.amount, &allocations)
                .map_err(|e| Error::Invalid(format!("{}: {e}", led.name)))?;
            for a in &allocations {
                if let Some(d) = &a.due_date {
                    check_date(d)?;
                }
                let name = a.name.trim();
                let exists: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM bill_allocations b JOIN vouchers v ON v.id=b.voucher_id AND v.cancelled=0
                     WHERE b.ledger_id=? AND b.bill_name=? COLLATE NOCASE AND b.ref_type IN ('New','Advance') AND b.voucher_id<>?",
                )
                .bind(l.ledger_id).bind(name).bind(v.id.unwrap_or(-1))
                .fetch_one(&self.pool).await?;
                match a.ref_type {
                    RefType::Agst
                        if exists == 0
                            && !(name.eq_ignore_ascii_case(OPENING_BILL) && led.opening != 0) =>
                    {
                        return invalid(format!(
                            "{}: no bill '{name}' to settle against",
                            led.name
                        ));
                    }
                    RefType::New | RefType::Advance if exists > 0 => {
                        return invalid(format!(
                            "{}: bill '{name}' already exists; use Agst Ref",
                            led.name
                        ));
                    }
                    _ => {}
                }
            }
            out.push(LineBills {
                line: i,
                allocations,
            });
        }
        Ok(out)
    }

    /// Validate item lines and give each its signed quantity (+ in / - out) and value.
    async fn prepare_stock(
        &self,
        base: BaseType,
        v: &VoucherInput,
    ) -> Result<Vec<(StockLine, Qty, i64)>> {
        if v.stock.is_empty() {
            return Ok(vec![]);
        }
        let direction = match (base, &v.invoice) {
            (BaseType::StockJournal, _) => 0,
            (_, Some(_)) => -base.invoice_party_sign().unwrap_or(1), // sales/debit note out, purchase/credit note in
            _ => return invalid("Item lines are only allowed in invoices and stock journals"),
        };
        let items = self.stock_items().await?;
        let godowns = self.godowns().await?;
        let ledgers = self.ledgers().await?;
        let mut out = Vec::new();
        for s in &v.stock {
            let item = items
                .iter()
                .find(|i| i.id == s.item_id)
                .ok_or_else(|| Error::Invalid("Stock item not found".into()))?;
            if !godowns.iter().any(|g| g.id == s.godown_id) {
                return invalid("Godown not found");
            }
            if s.qty == 0 || s.rate < 0 {
                return invalid(format!(
                    "{}: quantity must be non-zero and rate not negative",
                    item.name
                ));
            }
            let signed = if direction == 0 {
                s.qty
            } else {
                if s.qty < 0 {
                    return invalid(format!(
                        "{}: invoice quantities must be positive",
                        item.name
                    ));
                }
                if !s
                    .ledger_id
                    .map(|l| ledgers.iter().any(|x| x.id == l))
                    .unwrap_or(false)
                {
                    return invalid(format!("{}: choose the sales/purchase ledger", item.name));
                }
                direction * s.qty
            };
            out.push((s.clone(), signed, line_amount(s.qty, s.rate)));
        }
        Ok(out)
    }

    /// Outward lines may not take an item's stock in a godown below zero on the voucher date.
    async fn check_negative_stock(
        &self,
        stock: &[(StockLine, Qty, i64)],
        date: &str,
        exclude: Option<i64>,
    ) -> Result<()> {
        let mut net: Vec<((i64, i64), Qty)> = Vec::new();
        for (s, q, _) in stock {
            match net.iter_mut().find(|(k, _)| *k == (s.item_id, s.godown_id)) {
                Some(e) => e.1 += q,
                None => net.push(((s.item_id, s.godown_id), *q)),
            }
        }
        for ((item, godown), q) in net.into_iter().filter(|(_, q)| *q < 0) {
            let available = self.available(item, godown, date, exclude).await?;
            if available + q < 0 {
                let name: String = sqlx::query_scalar("SELECT name FROM stock_items WHERE id=?")
                    .bind(item)
                    .fetch_one(&self.pool)
                    .await?;
                let g: String = sqlx::query_scalar("SELECT name FROM godowns WHERE id=?")
                    .bind(godown)
                    .fetch_one(&self.pool)
                    .await?;
                return invalid(format!(
                    "Insufficient stock of {name} in {g}: {} available, {} required",
                    format_qty(available),
                    format_qty(-q),
                ));
            }
        }
        Ok(())
    }

    async fn prepare_lines(&self, base: BaseType, v: &VoucherInput) -> Result<Prepared> {
        let ledgers = self.ledgers().await?;
        let exists = |id: i64| ledgers.iter().any(|l| l.id == id);
        let stock = self.prepare_stock(base, v).await?;
        if base == BaseType::StockJournal {
            if v.invoice.is_some() || !v.lines.is_empty() {
                return invalid("A stock journal has item lines only");
            }
            if stock.is_empty() {
                return invalid("A stock journal needs at least one item line");
            }
            return Ok(Prepared {
                lines: vec![],
                gst: vec![],
                gst_items: vec![],
                gst_natures: vec![],
                reverse_charge: false,
                supply_kind: SupplyKind::Regular,
                party: None,
                pos: String::new(),
                bills: vec![],
                stock,
            });
        }
        if let Some(inv) = &v.invoice {
            // Item lines become taxable lines on their sales/purchase ledgers.
            let items_master = if stock.is_empty() {
                vec![]
            } else {
                self.stock_items().await?
            };
            let kind = SupplyKind::parse(&inv.supply_kind)
                .ok_or_else(|| Error::Invalid("Unknown supply type".into()))?;
            let outward = matches!(base, BaseType::Sales | BaseType::CreditNote);
            if kind.zero_rated() && !outward {
                return invalid(
                    "Exports and SEZ supplies are recorded on Sales or Credit Note vouchers",
                );
            }
            if kind.zero_rated() && inv.reverse_charge {
                return invalid("Reverse charge does not apply to exports or SEZ supplies");
            }
            let mut all_items: Vec<InvoiceItem> = Vec::new();
            let mut gst_items: Vec<Option<(i64, Qty)>> = Vec::new();
            let mut gst_natures: Vec<TaxNature> = Vec::new();
            for (s, _, amount) in &stock {
                let item = items_master
                    .iter()
                    .find(|i| i.id == s.item_id)
                    .expect("validated in prepare_stock");
                let nature = TaxNature::parse(&item.tax_nature).unwrap_or(TaxNature::Taxable);
                // Rate master (by HSN and date) first, then the item's own rate.
                let (rate, cess) = self.rate_for_item(item.id, &v.date).await?;
                let rate = s.gst_rate_bp.unwrap_or(rate);
                if nature != TaxNature::Taxable && rate != 0 {
                    return invalid(format!(
                        "{} is {:?}: it cannot carry a GST rate",
                        item.name, nature
                    ));
                }
                all_items.push(InvoiceItem {
                    ledger_id: s.ledger_id.unwrap_or(0),
                    taxable: *amount,
                    rate_bp: rate,
                    cess_bp: if nature == TaxNature::Taxable {
                        cess
                    } else {
                        0
                    },
                });
                gst_items.push(Some((s.item_id, s.qty)));
                gst_natures.push(nature);
            }
            for it in &inv.items {
                let nature = ledgers
                    .iter()
                    .find(|l| l.id == it.ledger_id)
                    .and_then(|l| TaxNature::parse(&l.tax_nature))
                    .unwrap_or(TaxNature::Taxable);
                if nature != TaxNature::Taxable && (it.rate_bp != 0 || it.cess_bp != 0) {
                    return invalid(format!(
                        "Ledger for {:?} supplies cannot carry a GST rate",
                        nature
                    ));
                }
                all_items.push(*it);
                gst_items.push(None);
                gst_natures.push(nature);
            }
            let party = ledgers
                .iter()
                .find(|l| l.id == inv.party_ledger_id)
                .ok_or_else(|| Error::Invalid("Party ledger not found".into()))?;
            if all_items.iter().any(|i| !exists(i.ledger_id)) {
                return invalid("Item ledger not found");
            }
            let company_state = self.info().await?.state_code;
            if company_state.is_empty() {
                return invalid(
                    "Set the company state (F11 Company) before recording GST invoices",
                );
            }
            let pos = if !inv.place_of_supply.is_empty() {
                inv.place_of_supply.clone()
            } else if kind.is_export() {
                "96".to_string() // other country
            } else {
                party.state_code.clone()
            };
            // Unregistered party with no state: treat as local supply.
            let pos = if pos.is_empty() {
                company_state.clone()
            } else {
                pos
            };
            let duty = |t: &str| {
                ledgers
                    .iter()
                    .find(|l| l.tax_type.as_deref() == Some(t))
                    .map(|l| l.id)
            };
            let duties = DutyLedgers {
                cgst: duty("CGST"),
                sgst: duty("SGST"),
                igst: duty("IGST"),
                cess: duty("CESS"),
            };
            let mode = if !kind.charges_tax() {
                voucher::TaxMode::None
            } else if inv.reverse_charge {
                voucher::TaxMode::ReverseCharge
            } else {
                voucher::TaxMode::Charge
            };
            let intra = pos == company_state && !kind.forces_igst();
            let (lines, taxes) =
                voucher::invoice_lines_with(base, party.id, &all_items, intra, duties, mode)?;
            Ok(Prepared {
                lines,
                gst: all_items.into_iter().zip(taxes).collect(),
                gst_items,
                gst_natures,
                reverse_charge: inv.reverse_charge,
                supply_kind: kind,
                party: Some(party.id),
                pos,
                bills: vec![],
                stock,
            })
        } else {
            if v.lines.iter().any(|l| !exists(l.ledger_id)) {
                return invalid("Ledger not found");
            }
            voucher::validate_balanced(&v.lines)?;
            let cash = self.cash_bank_ledgers().await?;
            voucher::validate_type_rules(base, &v.lines, |id| cash.contains(&id))?;
            Ok(Prepared {
                lines: v.lines.clone(),
                gst: vec![],
                gst_items: vec![],
                gst_natures: vec![],
                reverse_charge: false,
                supply_kind: SupplyKind::Regular,
                party: None,
                pos: String::new(),
                bills: vec![],
                stock,
            })
        }
    }

    /// Create or alter a voucher in one transaction. Returns the voucher id.
    pub async fn save_voucher(&self, v: VoucherInput) -> Result<i64> {
        check_date(&v.date)?;
        self.check_unlocked(&v.date).await?;
        let info = self.info().await?;
        if v.date < info.books_from {
            return invalid(format!(
                "Date is before the books beginning date {}",
                info.books_from
            ));
        }
        let (base_name, prefix, suffix, next): (String, String, String, i64) = sqlx::query_as(
            "SELECT base_type,prefix,suffix,next_number FROM voucher_types WHERE id=?",
        )
        .bind(v.voucher_type_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| Error::Invalid("Voucher type not found".into()))?;
        let base = BaseType::from_name(&base_name)
            .ok_or_else(|| Error::Invalid(format!("Unknown base type {base_name}")))?;
        if let Some(b) = &v.extra.bank {
            if !matches!(base, BaseType::Payment | BaseType::Receipt | BaseType::Contra) {
                return invalid("Bank allocation applies to payment, receipt and contra vouchers");
            }
            if !TXN_TYPES.contains(&b.txn_type.as_str()) {
                return invalid("Unknown transaction type");
            }
            if let Some(d) = &b.inst_date {
                check_date(d)?;
            }
            if b.inst_no.len() > 30 || b.bank_name.len() > 60 {
                return invalid("Instrument number or bank name is too long");
            }
        }
        if let Some(d) = &v.extra.dispatch {
            if !matches!(base, BaseType::Sales | BaseType::Purchase | BaseType::CreditNote | BaseType::DebitNote) {
                return invalid("Dispatch details apply to sales, purchase, credit note and debit note vouchers");
            }
            let all = [&d.delivery_note, &d.dispatch_doc, &d.dispatch_through, &d.destination, &d.vehicle_no, &d.order_no, &d.terms];
            if all.iter().any(|f| f.chars().count() > 60) {
                return invalid("Dispatch detail fields are limited to 60 characters");
            }
        }
        if v.extra.post_dated && v.extra.bank.as_ref().and_then(|b| b.inst_date.as_ref()).is_none() {
            return invalid("A post-dated voucher needs an instrument date in its bank allocation");
        }
        let in_books = base.affects_books() && !v.extra.optional;
        let before = match v.id {
            Some(id) => {
                self.require(Perm::VoucherAlter)?;
                let b = self.voucher(id).await?;
                if b.cancelled {
                    return invalid("Cancelled vouchers cannot be altered");
                }
                self.check_unlocked(&b.date).await?;
                // Never drop stock movements silently by re-saving without the item lines.
                if !b.stock.is_empty() && v.stock.is_empty() {
                    return invalid("This voucher has item lines and must be altered with its items. Imported item vouchers can be cancelled and re-entered");
                }
                Some(b)
            }
            None => {
                self.require(Perm::VoucherCreate)?;
                None
            }
        };
        let auto_number = v.number.trim().is_empty();
        let number = match (&before, auto_number) {
            (_, false) => v.number.trim().to_string(),
            (Some(b), true) => b.number.clone(),
            (None, true) => format!("{prefix}{next}{suffix}"),
        };
        let p = self.prepare(base, &v, &number).await?;
        if (v.invoice.is_some() || !v.stock.is_empty())
            && (!v.cost.is_empty() || !v.forex.is_empty())
        {
            return invalid("Cost centres and foreign currency are supported on accounting vouchers, not on invoices");
        }
        self.check_cost(&p.lines, &v.cost).await?;
        self.check_forex(&p.lines, &v.forex).await?;
        self.check_negative_stock(&p.stock, &v.date, v.id).await?;
        let user = self.username();

        let mut tx = self.pool.begin().await?;
        let id = if let (Some(id), Some(before)) = (v.id, &before) {
            sqlx::query("UPDATE vouchers SET voucher_type_id=?,number=?,date=?,reference=?,narration=?,party_ledger_id=?,place_of_supply=?,is_invoice=?,in_books=?,reverse_charge=?,supply_kind=?,optional=?,post_dated=?,updated_at=datetime('now') WHERE id=?")
                .bind(v.voucher_type_id).bind(&number).bind(&v.date).bind(&v.reference).bind(&v.narration)
                .bind(p.party).bind(&p.pos).bind(v.invoice.is_some()).bind(in_books)
                .bind(p.reverse_charge).bind(p.supply_kind.as_str()).bind(v.extra.optional).bind(v.extra.post_dated).bind(id)
                .execute(&mut *tx).await?;
            sqlx::query("DELETE FROM journal_lines WHERE voucher_id=?")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM gst_lines WHERE voucher_id=?")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM inventory_lines WHERE voucher_id=?")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM bill_allocations WHERE voucher_id=?")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM cost_allocations WHERE voucher_id=?")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            audit_tx(
                &mut tx,
                &user,
                "alter",
                id,
                &serde_json::to_string(before).unwrap_or_default(),
            )
            .await?;
            id
        } else {
            if auto_number {
                sqlx::query("UPDATE voucher_types SET next_number=next_number+1 WHERE id=?")
                    .bind(v.voucher_type_id)
                    .execute(&mut *tx)
                    .await?;
            }
            let id = sqlx::query("INSERT INTO vouchers (voucher_type_id,number,date,reference,narration,party_ledger_id,place_of_supply,is_invoice,in_books,reverse_charge,supply_kind,optional,post_dated) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)")
                .bind(v.voucher_type_id).bind(&number).bind(&v.date).bind(&v.reference).bind(&v.narration)
                .bind(p.party).bind(&p.pos).bind(v.invoice.is_some()).bind(in_books)
                .bind(p.reverse_charge).bind(p.supply_kind.as_str()).bind(v.extra.optional).bind(v.extra.post_dated)
                .execute(&mut *tx).await?.last_insert_rowid();
            audit_tx(
                &mut tx,
                &user,
                "create",
                id,
                &format!("{base_name} {number} {}", v.date),
            )
            .await?;
            id
        };
        sqlx::query("DELETE FROM voucher_bank WHERE voucher_id=?").bind(id).execute(&mut *tx).await?;
        if let Some(b) = &v.extra.bank {
            sqlx::query("INSERT INTO voucher_bank (voucher_id,txn_type,inst_no,inst_date,bank_name) VALUES (?,?,?,?,?)")
                .bind(id).bind(&b.txn_type).bind(b.inst_no.trim()).bind(&b.inst_date).bind(b.bank_name.trim())
                .execute(&mut *tx).await?;
        }
        sqlx::query("DELETE FROM voucher_dispatch WHERE voucher_id=?").bind(id).execute(&mut *tx).await?;
        if let Some(d) = &v.extra.dispatch {
            sqlx::query("INSERT INTO voucher_dispatch (voucher_id,delivery_note,dispatch_doc,dispatch_through,destination,vehicle_no,order_no,terms) VALUES (?,?,?,?,?,?,?,?)")
                .bind(id).bind(d.delivery_note.trim()).bind(d.dispatch_doc.trim()).bind(d.dispatch_through.trim()).bind(d.destination.trim())
                .bind(d.vehicle_no.trim()).bind(d.order_no.trim()).bind(d.terms.trim())
                .execute(&mut *tx).await?;
        }
        insert_lines(&mut tx, id, &p.lines).await?;
        for f in &v.forex {
            sqlx::query("UPDATE journal_lines SET forex_amount=?, rate_e4=? WHERE voucher_id=? AND line_no=?")
                .bind(f.amount).bind(f.rate_e4).bind(id).bind(f.line as i64).execute(&mut *tx).await?;
        }
        for a in &v.cost {
            sqlx::query("INSERT INTO cost_allocations (voucher_id,line_no,cost_centre_id,amount) VALUES (?,?,?,?)")
                .bind(id).bind(a.line as i64).bind(a.cost_centre_id).bind(a.amount).execute(&mut *tx).await?;
        }
        insert_bills(&mut tx, id, &p.lines, &p.bills).await?;
        for (((it, t), item), nature) in p.gst.iter().zip(&p.gst_items).zip(&p.gst_natures) {
            sqlx::query("INSERT INTO gst_lines (voucher_id,ledger_id,taxable,rate_bp,cess_bp,cgst,sgst,igst,cess,item_id,qty,tax_nature) VALUES (?,?,?,?,?,?,?,?,?,?,?,?)")
                .bind(id).bind(it.ledger_id).bind(it.taxable).bind(it.rate_bp).bind(it.cess_bp)
                .bind(t.cgst).bind(t.sgst).bind(t.igst).bind(t.cess)
                .bind(item.map(|x| x.0)).bind(item.map(|x| x.1)).bind(nature.as_str())
                .execute(&mut *tx).await?;
        }
        for (i, (s, q, amount)) in p.stock.iter().enumerate() {
            sqlx::query("INSERT INTO inventory_lines (voucher_id,line_no,item_id,godown_id,qty,rate,amount,ledger_id) VALUES (?,?,?,?,?,?,?,?)")
                .bind(id).bind(i as i64).bind(s.item_id).bind(s.godown_id).bind(q).bind(s.rate).bind(amount).bind(s.ledger_id)
                .execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(id)
    }

    pub async fn voucher(&self, id: i64) -> Result<VoucherDetail> {
        self.require_any(&[Perm::VoucherCreate, Perm::VoucherAlter, Perm::Reports])?;
        let row: VoucherRow = sqlx::query_as(
            "SELECT v.voucher_type_id,t.name,t.base_type,v.number,v.date,v.reference,v.narration,v.party_ledger_id,v.place_of_supply,v.is_invoice,v.cancelled,v.reverse_charge,v.supply_kind,v.optional,v.post_dated
             FROM vouchers v JOIN voucher_types t ON t.id=v.voucher_type_id WHERE v.id=?",
        ).bind(id).fetch_optional(&self.pool).await?.ok_or_else(|| Error::Invalid("Voucher not found".into()))?;
        let lines = sqlx::query_as::<_, (i64, i64)>(
            "SELECT ledger_id, amount FROM journal_lines WHERE voucher_id=? ORDER BY line_no",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|(ledger_id, amount)| Line { ledger_id, amount })
        .collect();
        let gst = sqlx::query_as("SELECT ledger_id,taxable,rate_bp,cess_bp,cgst,sgst,igst,cess FROM gst_lines WHERE voucher_id=? ORDER BY id")
            .bind(id).fetch_all(&self.pool).await?;
        let rows: Vec<(i64, String, String, i64, Option<String>)> = sqlx::query_as(
            "SELECT line_no, ref_type, bill_name, amount, due_date FROM bill_allocations WHERE voucher_id=? ORDER BY line_no, id",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?;
        let mut bills: Vec<LineBills> = Vec::new();
        for (line, t, name, amount, due_date) in rows {
            let a = Allocation {
                ref_type: RefType::parse(&t).unwrap_or(RefType::OnAccount),
                name,
                amount,
                due_date,
            };
            match bills.iter_mut().find(|b| b.line == line as usize) {
                Some(b) => b.allocations.push(a),
                None => bills.push(LineBills {
                    line: line as usize,
                    allocations: vec![a],
                }),
            }
        }
        let stock = sqlx::query_as::<_, (i64, i64, i64, i64, Option<i64>)>(
            "SELECT item_id, godown_id, qty, rate, ledger_id FROM inventory_lines WHERE voucher_id=? ORDER BY line_no",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|(item_id, godown_id, qty, rate, ledger_id)| StockLine {
            item_id,
            godown_id,
            // Invoices carry positive quantities; stock journals keep the sign.
            qty: if row.9 { qty.abs() } else { qty },
            rate,
            ledger_id,
            gst_rate_bp: None,
        })
        .collect();
        let cost = self.cost_allocations(id).await?;
        let forex = self.forex_amounts(id).await?;
        let bank = sqlx::query_as::<_, (String, String, Option<String>, String)>("SELECT txn_type,inst_no,inst_date,bank_name FROM voucher_bank WHERE voucher_id=?")
            .bind(id).fetch_optional(&self.pool).await?
            .map(|(txn_type, inst_no, inst_date, bank_name)| BankDetail { txn_type, inst_no, inst_date, bank_name });
        let dispatch = sqlx::query_as::<_, Dispatch>("SELECT delivery_note,dispatch_doc,dispatch_through,destination,vehicle_no,order_no,terms FROM voucher_dispatch WHERE voucher_id=?")
            .bind(id).fetch_optional(&self.pool).await?;
        Ok(VoucherDetail {
            extra: VoucherExtra { optional: row.13, post_dated: row.14, bank, dispatch },
            cost,
            forex,
            stock,
            bills,
            id,
            voucher_type_id: row.0,
            voucher_type: row.1,
            base_type: row.2,
            number: row.3,
            date: row.4,
            reference: row.5,
            narration: row.6,
            party_ledger_id: row.7,
            place_of_supply: row.8,
            is_invoice: row.9,
            cancelled: row.10,
            reverse_charge: row.11,
            supply_kind: row.12,
            lines,
            gst,
        })
    }

    /// Cancel: the voucher and its lines stay for audit, but stop affecting books.
    pub async fn cancel_voucher(&self, id: i64, reason: &str) -> Result<()> {
        self.require(Perm::VoucherAlter)?;
        let v = self.voucher(id).await?;
        if v.cancelled {
            return invalid("Voucher is already cancelled");
        }
        self.check_unlocked(&v.date).await?;
        let mut tx = self.pool.begin().await?;
        sqlx::query("UPDATE vouchers SET cancelled=1, updated_at=datetime('now') WHERE id=?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        audit_tx(
            &mut tx,
            &self.username(),
            "cancel",
            id,
            &format!("{} {} reason: {reason}", v.voucher_type, v.number),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}

pub(crate) async fn insert_lines(
    tx: &mut Transaction<'_, Sqlite>,
    voucher_id: i64,
    lines: &[Line],
) -> Result<()> {
    for (i, l) in lines.iter().enumerate() {
        sqlx::query(
            "INSERT INTO journal_lines (voucher_id,line_no,ledger_id,amount) VALUES (?,?,?,?)",
        )
        .bind(voucher_id)
        .bind(i as i64)
        .bind(l.ledger_id)
        .bind(l.amount)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

pub(crate) async fn insert_bills(
    tx: &mut Transaction<'_, Sqlite>,
    voucher_id: i64,
    lines: &[Line],
    bills: &[LineBills],
) -> Result<()> {
    for b in bills {
        for a in &b.allocations {
            sqlx::query("INSERT INTO bill_allocations (voucher_id,line_no,ledger_id,ref_type,bill_name,amount,due_date) VALUES (?,?,?,?,?,?,?)")
                .bind(voucher_id).bind(b.line as i64).bind(lines[b.line].ledger_id).bind(a.ref_type.as_str())
                .bind(a.name.trim()).bind(a.amount).bind(&a.due_date)
                .execute(&mut **tx).await?;
        }
    }
    Ok(())
}

async fn audit_tx(
    tx: &mut Transaction<'_, Sqlite>,
    user: &str,
    action: &str,
    id: i64,
    detail: &str,
) -> Result<()> {
    sqlx::query("INSERT INTO audit_log (action,entity,entity_id,detail,username) VALUES (?,'voucher',?,?,?)")
        .bind(action)
        .bind(id)
        .bind(detail)
        .bind(user)
        .execute(&mut **tx)
        .await?;
    Ok(())
}
