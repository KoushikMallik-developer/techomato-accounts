//! GST returns from posted GST lines: GSTR-1 sections, GSTR-3B tables with statutory ITC
//! utilisation, and a GSTR-1 JSON export in the offline-tool layout.
//!
//! Direction: Sales and Credit Notes are outward supplies (Credit Note = sales return,
//! negative); Purchases and Debit Notes are inward (Debit Note = purchase return, negative).
use crate::payroll::ratio;
use crate::reports::check_period;
use crate::{invalid, Company, Perm, Result};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use techomato_engine::gst::{
    b2cl_threshold, utilise_itc, SupplyKind, TaxNature, TaxSplit, Utilisation,
};

/// One posted GST line with its voucher context.
#[derive(Debug, Clone, sqlx::FromRow)]
struct GLine {
    voucher_id: i64,
    date: String,
    number: String,
    base_type: String,
    party: String,
    gstin: String,
    place_of_supply: String,
    reverse_charge: bool,
    supply_kind: String,
    tax_nature: String,
    rate_bp: i64,
    taxable: i64,
    cgst: i64,
    sgst: i64,
    igst: i64,
    cess: i64,
    qty: Option<i64>,
    hsn: String,
    uqc: String,
    blocked: bool,
    itc_use: String,
}

/// Route a purchase line's tax by what its inputs are used for: exempt-use credit is reversed in full,
/// common-use credit is collected so the exempt share can be reversed.
fn use_of(itc_use: &str, sign: i64, t: TaxSplit, reversed: &mut TaxTotals, common: &mut TaxTotals) {
    match itc_use {
        "Exempt" => reversed.add(sign, 0, t),
        "Common" => common.add(sign, 0, t),
        _ => {}
    }
}

impl GLine {
    fn kind(&self) -> SupplyKind {
        SupplyKind::parse(&self.supply_kind).unwrap_or_default()
    }
    fn nature(&self) -> TaxNature {
        TaxNature::parse(&self.tax_nature).unwrap_or(TaxNature::Taxable)
    }
    fn outward(&self) -> bool {
        matches!(self.base_type.as_str(), "Sales" | "Credit Note")
    }
    /// +1 for sales/purchases, -1 for returns (credit note / debit note).
    fn sign(&self) -> i64 {
        if matches!(self.base_type.as_str(), "Credit Note" | "Debit Note") {
            -1
        } else {
            1
        }
    }
    fn taxes(&self) -> TaxSplit {
        TaxSplit {
            cgst: self.cgst,
            sgst: self.sgst,
            igst: self.igst,
            cess: self.cess,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct TaxTotals {
    pub taxable: i64,
    pub igst: i64,
    pub cgst: i64,
    pub sgst: i64,
    pub cess: i64,
}

impl TaxTotals {
    fn add(&mut self, sign: i64, taxable: i64, t: TaxSplit) {
        self.taxable += sign * taxable;
        self.igst += sign * t.igst;
        self.cgst += sign * t.cgst;
        self.sgst += sign * t.sgst;
        self.cess += sign * t.cess;
    }
    fn split(&self) -> TaxSplit {
        TaxSplit {
            cgst: self.cgst,
            sgst: self.sgst,
            igst: self.igst,
            cess: self.cess,
        }
    }
}

/// An invoice (or note) at one rate.
#[derive(Debug, Clone, Default, Serialize)]
pub struct GstRow {
    pub voucher_id: i64,
    pub date: String,
    pub number: String,
    pub base_type: String,
    pub party: String,
    pub gstin: String,
    pub place_of_supply: String,
    pub reverse_charge: bool,
    pub supply_kind: String,
    pub rate_bp: i64,
    pub invoice_value: i64,
    pub taxable: i64,
    pub cgst: i64,
    pub sgst: i64,
    pub igst: i64,
    pub cess: i64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct B2csRow {
    pub place_of_supply: String,
    pub inter_state: bool,
    pub rate_bp: i64,
    pub totals: TaxTotals,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct NilRow {
    /// "Inter-state to registered" etc.
    pub description: String,
    pub code: &'static str,
    pub exempt: i64,
    pub nil_rated: i64,
    pub non_gst: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct HsnRow {
    pub hsn: String,
    pub unit: String,
    pub qty: i64,
    pub rate_bp: i64,
    pub taxable: i64,
    pub igst: i64,
    pub cgst: i64,
    pub sgst: i64,
    pub cess: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Gstr1 {
    /// 4A/4B/6B/6C: registered recipients (incl. reverse charge and SEZ).
    pub b2b: Vec<GstRow>,
    /// 5: inter-state B2C invoices above the date-effective threshold.
    pub b2cl: Vec<GstRow>,
    /// 7: other B2C, summarised by place of supply and rate.
    pub b2cs: Vec<B2csRow>,
    /// 6A: exports.
    pub exp: Vec<GstRow>,
    /// 9B: credit notes (sales returns), negative values.
    pub notes: Vec<GstRow>,
    /// 8: nil-rated, exempt and non-GST outward supplies.
    pub nil: Vec<NilRow>,
    /// 12: HSN-wise summary (sales less credit notes).
    pub hsn: Vec<HsnRow>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Gstr3b {
    /// 3.1(a) outward taxable supplies (other than zero/nil/exempt).
    pub outward_taxable: TaxTotals,
    /// 3.1(b) zero-rated (exports, SEZ).
    pub outward_zero_rated: TaxTotals,
    /// 3.1(c) nil-rated and exempted.
    pub outward_nil_exempt: i64,
    /// 3.1(d) inward supplies liable to reverse charge.
    pub inward_reverse_charge: TaxTotals,
    /// 3.1(e) non-GST outward.
    pub outward_non_gst: i64,
    /// Outward supplies where the recipient pays tax (reported, no tax payable by us).
    pub outward_reverse_charge: TaxTotals,
    /// 4(A)(3) ITC on inward reverse-charge supplies.
    pub itc_reverse_charge: TaxTotals,
    /// 4(A)(5) all other ITC (purchases less purchase returns).
    pub itc_other: TaxTotals,
    /// 4(D)(1) ineligible ITC under Section 17(5): purchases on blocked ledgers.
    pub itc_blocked: TaxTotals,
    /// 4(B)(2) ITC reversed under Rules 42/43: all credit on exempt-use ledgers plus the exempt share of common-use credit.
    pub itc_reversed: TaxTotals,
    /// 4(C) net ITC available (blocked credit excluded; reversals not applied).
    pub itc_net: TaxTotals,
    /// 5: exempt/nil and non-GST inward supplies, inter- and intra-state.
    pub inward_exempt_inter: i64,
    pub inward_exempt_intra: i64,
    pub inward_non_gst_inter: i64,
    pub inward_non_gst_intra: i64,
    /// 6.1: forward-charge liability settled from ITC in the statutory order.
    pub payment: Utilisation,
    /// Reverse-charge tax, which must be paid in cash.
    pub reverse_charge_cash: TaxSplit,
}

impl Company {
    async fn glines(&self, from: &str, to: &str) -> Result<(Vec<GLine>, String, String)> {
        self.require(Perm::Reports)?;
        check_period(from, to)?;
        let info = self.info().await?;
        let lines = sqlx::query_as(
            "SELECT v.id AS voucher_id, v.date, v.number, t.base_type, COALESCE(p.name,'') AS party, COALESCE(p.gstin,'') AS gstin,
                    v.place_of_supply, v.reverse_charge, v.supply_kind, g.tax_nature, g.rate_bp, g.taxable,
                    g.cgst, g.sgst, g.igst, g.cess, g.qty, COALESCE(i.hsn,'') AS hsn,
                    COALESCE(NULLIF(u.uqc,''), u.symbol, '') AS uqc, COALESCE(bl.itc_blocked,0) AS blocked, COALESCE(bl.itc_use,'Taxable') AS itc_use
             FROM gst_lines g JOIN vouchers v ON v.id=g.voucher_id AND v.cancelled=0 AND v.in_books=1
             JOIN voucher_types t ON t.id=v.voucher_type_id
             LEFT JOIN ledgers p ON p.id=v.party_ledger_id LEFT JOIN ledgers bl ON bl.id=g.ledger_id
             LEFT JOIN stock_items i ON i.id=g.item_id LEFT JOIN units u ON u.id=i.unit_id
             WHERE v.date BETWEEN ? AND ? ORDER BY v.date, v.id, g.id",
        )
        .bind(from)
        .bind(to)
        .fetch_all(&self.pool)
        .await?;
        Ok((lines, info.state_code, info.gstin))
    }

    pub async fn gstr1(&self, from: &str, to: &str) -> Result<Gstr1> {
        let (lines, company_state, _) = self.glines(from, to).await?;
        let out: Vec<&GLine> = lines.iter().filter(|l| l.outward()).collect();

        // Invoice value per voucher: taxable plus tax actually charged on the invoice.
        let mut value: BTreeMap<i64, i64> = BTreeMap::new();
        for l in &out {
            let charged = if l.reverse_charge {
                0
            } else {
                l.taxes().total()
            };
            *value.entry(l.voucher_id).or_default() += l.taxable + charged;
        }
        let inter = |l: &GLine| {
            l.kind().forces_igst()
                || l.igst > 0
                || (!l.place_of_supply.is_empty() && l.place_of_supply != company_state)
        };

        // Aggregate per (voucher, rate).
        let mut per_inv: BTreeMap<(i64, i64), GstRow> = BTreeMap::new();
        let mut nil: BTreeMap<&'static str, NilRow> = BTreeMap::new();
        let mut b2cs: BTreeMap<(String, bool, i64), B2csRow> = BTreeMap::new();
        let mut hsn: BTreeMap<(String, String, i64), HsnRow> = BTreeMap::new();
        for l in &out {
            let s = l.sign();
            let h = hsn
                .entry((l.hsn.clone(), l.uqc.clone(), l.rate_bp))
                .or_insert_with(|| HsnRow {
                    hsn: l.hsn.clone(),
                    unit: l.uqc.clone(),
                    qty: 0,
                    rate_bp: l.rate_bp,
                    taxable: 0,
                    igst: 0,
                    cgst: 0,
                    sgst: 0,
                    cess: 0,
                });
            h.qty += s * l.qty.unwrap_or(0);
            h.taxable += s * l.taxable;
            h.igst += s * l.igst;
            h.cgst += s * l.cgst;
            h.sgst += s * l.sgst;
            h.cess += s * l.cess;

            if l.nature() != TaxNature::Taxable {
                let (code, description) = match (inter(l), !l.gstin.is_empty()) {
                    (true, true) => ("INTRB2B", "Inter-state supplies to registered persons"),
                    (false, true) => ("INTRAB2B", "Intra-state supplies to registered persons"),
                    (true, false) => ("INTRB2C", "Inter-state supplies to unregistered persons"),
                    (false, false) => ("INTRAB2C", "Intra-state supplies to unregistered persons"),
                };
                let n = nil.entry(code).or_insert_with(|| NilRow {
                    description: description.into(),
                    code,
                    ..Default::default()
                });
                match l.nature() {
                    TaxNature::Exempt => n.exempt += s * l.taxable,
                    TaxNature::NilRated => n.nil_rated += s * l.taxable,
                    _ => n.non_gst += s * l.taxable,
                }
                continue;
            }
            let r = per_inv
                .entry((l.voucher_id, l.rate_bp))
                .or_insert_with(|| GstRow {
                    voucher_id: l.voucher_id,
                    date: l.date.clone(),
                    number: l.number.clone(),
                    base_type: l.base_type.clone(),
                    party: l.party.clone(),
                    gstin: l.gstin.clone(),
                    place_of_supply: l.place_of_supply.clone(),
                    reverse_charge: l.reverse_charge,
                    supply_kind: l.supply_kind.clone(),
                    rate_bp: l.rate_bp,
                    invoice_value: s * value[&l.voucher_id],
                    ..Default::default()
                });
            r.taxable += s * l.taxable;
            r.cgst += s * l.cgst;
            r.sgst += s * l.sgst;
            r.igst += s * l.igst;
            r.cess += s * l.cess;
        }

        let mut g = Gstr1 {
            b2b: vec![],
            b2cl: vec![],
            b2cs: vec![],
            exp: vec![],
            notes: vec![],
            nil: nil.into_values().collect(),
            hsn: hsn.into_values().collect(),
        };
        for r in per_inv.into_values() {
            let kind = SupplyKind::parse(&r.supply_kind).unwrap_or_default();
            let is_inter = kind.forces_igst() || r.igst > 0 || r.place_of_supply != company_state;
            if r.base_type == "Credit Note" {
                g.notes.push(r);
            } else if kind.is_export() {
                g.exp.push(r);
            } else if !r.gstin.is_empty() {
                g.b2b.push(r);
            } else if is_inter && r.invoice_value > b2cl_threshold(&r.date) {
                g.b2cl.push(r);
            } else {
                let e = b2cs
                    .entry((r.place_of_supply.clone(), is_inter, r.rate_bp))
                    .or_insert_with(|| B2csRow {
                        place_of_supply: r.place_of_supply.clone(),
                        inter_state: is_inter,
                        rate_bp: r.rate_bp,
                        totals: TaxTotals::default(),
                    });
                e.totals.add(
                    1,
                    r.taxable,
                    TaxSplit {
                        cgst: r.cgst,
                        sgst: r.sgst,
                        igst: r.igst,
                        cess: r.cess,
                    },
                );
            }
        }
        g.b2cs = b2cs.into_values().collect();
        Ok(g)
    }

    pub async fn gstr3b(&self, from: &str, to: &str) -> Result<Gstr3b> {
        let (lines, company_state, _) = self.glines(from, to).await?;
        let mut r = Gstr3b {
            outward_taxable: TaxTotals::default(),
            outward_zero_rated: TaxTotals::default(),
            outward_nil_exempt: 0,
            inward_reverse_charge: TaxTotals::default(),
            outward_non_gst: 0,
            outward_reverse_charge: TaxTotals::default(),
            itc_reverse_charge: TaxTotals::default(),
            itc_other: TaxTotals::default(),
            itc_blocked: TaxTotals::default(),
            itc_reversed: TaxTotals::default(),
            itc_net: TaxTotals::default(),
            inward_exempt_inter: 0,
            inward_exempt_intra: 0,
            inward_non_gst_inter: 0,
            inward_non_gst_intra: 0,
            payment: Utilisation::default(),
            reverse_charge_cash: TaxSplit::default(),
        };
        let mut common = TaxTotals::default();
        for l in &lines {
            let s = l.sign();
            let t = l.taxes();
            let inter =
                l.igst > 0 || (!l.place_of_supply.is_empty() && l.place_of_supply != company_state);
            match (l.outward(), l.nature()) {
                (true, TaxNature::Exempt | TaxNature::NilRated) => {
                    r.outward_nil_exempt += s * l.taxable
                }
                (true, TaxNature::NonGst) => r.outward_non_gst += s * l.taxable,
                (true, _) if l.kind().zero_rated() => r.outward_zero_rated.add(s, l.taxable, t),
                (true, _) if l.reverse_charge => r.outward_reverse_charge.add(s, l.taxable, t),
                (true, _) => r.outward_taxable.add(s, l.taxable, t),
                (false, TaxNature::NonGst) if inter => r.inward_non_gst_inter += s * l.taxable,
                (false, TaxNature::NonGst) => r.inward_non_gst_intra += s * l.taxable,
                (false, TaxNature::Exempt | TaxNature::NilRated) if inter => {
                    r.inward_exempt_inter += s * l.taxable
                }
                (false, TaxNature::Exempt | TaxNature::NilRated) => {
                    r.inward_exempt_intra += s * l.taxable
                }
                (false, _) if l.reverse_charge => {
                    r.inward_reverse_charge.add(s, l.taxable, t);
                    if l.blocked {
                        r.itc_blocked.add(s, l.taxable, t);
                    } else {
                        r.itc_reverse_charge.add(s, l.taxable, t);
                        use_of(&l.itc_use, s, t, &mut r.itc_reversed, &mut common);
                    }
                }
                (false, _) if l.blocked => r.itc_blocked.add(s, l.taxable, t),
                (false, _) => {
                    r.itc_other.add(s, l.taxable, t);
                    use_of(&l.itc_use, s, t, &mut r.itc_reversed, &mut common);
                }
            }
        }
        // Rule 42 (monthly, provisional): common credit x exempt turnover / total turnover.
        let exempt = r.outward_nil_exempt.max(0);
        let turnover =
            r.outward_taxable.taxable + r.outward_zero_rated.taxable + r.outward_nil_exempt;
        if turnover > 0 && exempt > 0 {
            let c = common.split();
            let share = |x: i64| ratio(x.max(0), exempt.min(turnover), turnover);
            r.itc_reversed.add(
                1,
                0,
                TaxSplit {
                    cgst: share(c.cgst),
                    sgst: share(c.sgst),
                    igst: share(c.igst),
                    cess: share(c.cess),
                },
            );
        }
        r.itc_net.add(1, 0, r.itc_reverse_charge.split());
        r.itc_net.add(1, 0, r.itc_other.split());
        let rev = r.itc_reversed.split();
        r.itc_net.add(
            1,
            0,
            TaxSplit {
                cgst: -rev.cgst,
                sgst: -rev.sgst,
                igst: -rev.igst,
                cess: -rev.cess,
            },
        );
        let mut liability = TaxTotals::default();
        liability.add(1, 0, r.outward_taxable.split());
        liability.add(1, 0, r.outward_zero_rated.split());
        let credit = r.itc_net.split();
        let clamp = |t: TaxSplit| TaxSplit {
            cgst: t.cgst.max(0),
            sgst: t.sgst.max(0),
            igst: t.igst.max(0),
            cess: t.cess.max(0),
        };
        r.payment = utilise_itc(clamp(liability.split()), clamp(credit));
        r.reverse_charge_cash = clamp(r.inward_reverse_charge.split());
        Ok(r)
    }

    /// GSTR-1 JSON in the GST offline-tool layout for one tax period (one calendar month).
    /// Returns the JSON and warnings about anything not exported.
    /// shortcut: GSTN publishes no official schema; field names follow the offline tool's
    /// commonly documented layout. Validate in the GST Offline Tool before uploading.
    pub async fn gstr1_json(&self, from: &str, to: &str) -> Result<(Value, Vec<String>)> {
        if from.get(..7) != to.get(..7) {
            return invalid(
                "GSTR-1 JSON is prepared per tax period: set the period to a single month (Alt+F2)",
            );
        }
        let info = self.info().await?;
        if info.gstin.is_empty() {
            return invalid("Set the company GSTIN (F11) before exporting GSTR-1");
        }
        let g = self.gstr1(from, to).await?;
        let mut warnings = Vec::new();
        let amt = |p: i64| p as f64 / 100.0; // serialisation only; all arithmetic above is in paise
        let rt = |bp: i64| bp as f64 / 100.0;
        let dt = |d: &str| format!("{}-{}-{}", &d[8..10], &d[5..7], &d[0..4]);
        let fp = format!("{}{}", &to[5..7], &to[0..4]);
        let item = |r: &GstRow, i: usize| {
            json!({
                "num": i + 1,
                "itm_det": { "txval": amt(r.taxable), "rt": rt(r.rate_bp), "iamt": amt(r.igst), "camt": amt(r.cgst), "samt": amt(r.sgst), "csamt": amt(r.cess) }
            })
        };
        // Group rows of the same invoice.
        fn invoices(rows: &[GstRow]) -> Vec<Vec<&GstRow>> {
            let mut out: Vec<Vec<&GstRow>> = Vec::new();
            for r in rows {
                match out.last_mut() {
                    Some(v) if v[0].voucher_id == r.voucher_id => v.push(r),
                    _ => out.push(vec![r]),
                }
            }
            out
        }
        let mut b2b: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        for inv in invoices(&g.b2b) {
            let r = inv[0];
            let inv_typ = match SupplyKind::parse(&r.supply_kind).unwrap_or_default() {
                SupplyKind::SezWithTax => "SEWP",
                SupplyKind::SezLut => "SEWOP",
                _ => "R",
            };
            b2b.entry(r.gstin.clone()).or_default().push(json!({
                "inum": r.number, "idt": dt(&r.date), "val": amt(r.invoice_value), "pos": r.place_of_supply,
                "rchrg": if r.reverse_charge { "Y" } else { "N" }, "inv_typ": inv_typ,
                "itms": inv.iter().enumerate().map(|(i, x)| item(x, i)).collect::<Vec<_>>(),
            }));
        }
        let mut b2cl: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        for inv in invoices(&g.b2cl) {
            let r = inv[0];
            b2cl.entry(r.place_of_supply.clone())
                .or_default()
                .push(json!({
                    "inum": r.number, "idt": dt(&r.date), "val": amt(r.invoice_value),
                    "itms": inv.iter().enumerate().map(|(i, x)| item(x, i)).collect::<Vec<_>>(),
                }));
        }
        let mut exp: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
        for inv in invoices(&g.exp) {
            let r = inv[0];
            let typ = if r.supply_kind == "ExportLut" {
                "WOPAY"
            } else {
                "WPAY"
            };
            exp.entry(typ).or_default().push(json!({
                "inum": r.number, "idt": dt(&r.date), "val": amt(r.invoice_value),
                "itms": inv.iter().map(|x| json!({ "txval": amt(x.taxable), "rt": rt(x.rate_bp), "iamt": amt(x.igst), "csamt": amt(x.cess) })).collect::<Vec<_>>(),
            }));
        }
        let mut cdnr: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        for inv in invoices(&g.notes) {
            let r = inv[0];
            if r.gstin.is_empty() {
                warnings.push(format!("Credit note {} to an unregistered party is not exported (CDNUR not supported yet)", r.number));
                continue;
            }
            // Notes are reported with positive values; the note type carries the direction.
            let pos = |x: &GstRow| GstRow {
                taxable: -x.taxable,
                igst: -x.igst,
                cgst: -x.cgst,
                sgst: -x.sgst,
                cess: -x.cess,
                ..x.clone()
            };
            cdnr.entry(r.gstin.clone()).or_default().push(json!({
                "ntty": "C", "nt_num": r.number, "nt_dt": dt(&r.date), "val": amt(-r.invoice_value), "pos": r.place_of_supply,
                "rchrg": if r.reverse_charge { "Y" } else { "N" }, "inv_typ": "R",
                "itms": inv.iter().enumerate().map(|(i, x)| item(&pos(x), i)).collect::<Vec<_>>(),
            }));
        }
        if g.hsn.iter().any(|h| h.hsn.is_empty()) {
            warnings.push("Some outward lines have no HSN/SAC (accounting invoices or items without HSN); they are left out of the HSN table".into());
        }
        let mut doc = json!({ "gstin": info.gstin, "fp": fp });
        let obj = doc.as_object_mut().expect("object");
        if !b2b.is_empty() {
            obj.insert(
                "b2b".into(),
                Value::Array(
                    b2b.into_iter()
                        .map(|(ctin, inv)| json!({ "ctin": ctin, "inv": inv }))
                        .collect(),
                ),
            );
        }
        if !b2cl.is_empty() {
            obj.insert(
                "b2cl".into(),
                Value::Array(
                    b2cl.into_iter()
                        .map(|(pos, inv)| json!({ "pos": pos, "inv": inv }))
                        .collect(),
                ),
            );
        }
        if !g.b2cs.is_empty() {
            obj.insert("b2cs".into(), Value::Array(g.b2cs.iter().map(|r| json!({
                "sply_ty": if r.inter_state { "INTER" } else { "INTRA" }, "pos": r.place_of_supply, "typ": "OE",
                "txval": amt(r.totals.taxable), "rt": rt(r.rate_bp), "iamt": amt(r.totals.igst), "camt": amt(r.totals.cgst),
                "samt": amt(r.totals.sgst), "csamt": amt(r.totals.cess),
            })).collect()));
        }
        if !exp.is_empty() {
            obj.insert(
                "exp".into(),
                Value::Array(
                    exp.into_iter()
                        .map(|(t, inv)| json!({ "exp_typ": t, "inv": inv }))
                        .collect(),
                ),
            );
        }
        if !cdnr.is_empty() {
            obj.insert(
                "cdnr".into(),
                Value::Array(
                    cdnr.into_iter()
                        .map(|(ctin, nt)| json!({ "ctin": ctin, "nt": nt }))
                        .collect(),
                ),
            );
        }
        if !g.nil.is_empty() {
            obj.insert("nil".into(), json!({ "inv": g.nil.iter().map(|n| json!({
                "sply_ty": n.code, "expt_amt": amt(n.exempt), "nil_amt": amt(n.nil_rated), "ngsup_amt": amt(n.non_gst),
            })).collect::<Vec<_>>() }));
        }
        let hsn: Vec<Value> = g.hsn.iter().filter(|h| !h.hsn.is_empty()).enumerate().map(|(i, h)| json!({
            "num": i + 1, "hsn_sc": h.hsn, "uqc": if h.unit.is_empty() { "NA".to_string() } else { h.unit.clone() },
            "qty": h.qty as f64 / 1000.0, "rt": rt(h.rate_bp), "txval": amt(h.taxable),
            "iamt": amt(h.igst), "camt": amt(h.cgst), "samt": amt(h.sgst), "csamt": amt(h.cess),
        })).collect();
        if !hsn.is_empty() {
            obj.insert("hsn".into(), json!({ "data": hsn }));
        }
        Ok((doc, warnings))
    }
}
