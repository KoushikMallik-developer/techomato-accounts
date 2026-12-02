//! Streaming parser for Tally XML exports (Tally.ERP 9 / TallyPrime "Export > XML").
//! Reads ENVELOPE/.../TALLYMESSAGE children: GROUP, LEDGER, VOUCHER, UNIT, STOCKGROUP,
//! GODOWN, STOCKITEM. Handles UTF-16 (Tally's default export encoding) and UTF-8.
//! Sign convention: Tally amounts are negative for Debit; we flip to + Debit.
//! Inventory direction comes from the entry list (INVENTORYENTRIESIN/OUT) or ISDEEMEDPOSITIVE.
use crate::model::*;
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use rust_decimal::Decimal;
use std::collections::{BTreeMap, HashMap};
use std::str::FromStr;
use techomato_engine::inventory::parse_qty;
use techomato_engine::money::{parse_amount, round_to_paise};

/// Decode raw file bytes, honouring a UTF-16 BOM.
pub fn decode(bytes: &[u8]) -> String {
    let utf16 = |be: bool| {
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| {
                if be {
                    u16::from_be_bytes([c[0], c[1]])
                } else {
                    u16::from_le_bytes([c[0], c[1]])
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, ..] => utf16(false),
        [0xFE, 0xFF, ..] => utf16(true),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

/// Tally amount text -> paise in Techomato sign. Forex form "...= -₹ 8000.00" uses the base part.
fn tally_amount(s: &str) -> Result<i64, String> {
    let base = s.rsplit('=').next().unwrap_or(s);
    let numeric: String = base
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    parse_amount(&numeric).map(|p| -p)
}

/// Tally quantity text ("5 Nos", " -2.500 Kg") -> thousandths. Compound quantities
/// ("1 Box 2 Nos") keep their first number and are flagged.
fn tally_qty(s: &str) -> Result<(i64, bool), String> {
    let mut numbers = s.split_whitespace().filter(|t| {
        t.trim_start_matches('-')
            .chars()
            .next()
            .map(|c| c.is_ascii_digit())
            .unwrap_or(false)
    });
    let first = numbers
        .next()
        .ok_or_else(|| format!("no quantity in '{s}'"))?;
    let compound = numbers.next().is_some() || s.contains('=');
    Ok((parse_qty(first)?, compound))
}

/// Tally rate text ("100.00/Nos", "12.3456/Kg") -> paise per unit, rounded.
fn tally_rate(s: &str) -> Result<i64, String> {
    let base = s.split('/').next().unwrap_or(s);
    let base = base.rsplit('=').next().unwrap_or(base);
    let numeric: String = base
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if numeric.is_empty() {
        return Ok(0);
    }
    Decimal::from_str(&numeric)
        .map(round_to_paise)
        .map_err(|_| format!("bad rate '{s}'"))
}

fn tally_date(s: &str) -> Option<String> {
    let s = s.trim();
    (s.len() == 8 && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| format!("{}-{}-{}", &s[0..4], &s[4..6], &s[6..8]))
}

/// A godown/batch allocation found inside an inventory entry or stock item master.
#[derive(Default)]
struct Batch {
    godown: Option<String>,
    qty: Option<String>,
    amount: Option<String>,
}

/// An inventory entry collected from a voucher.
struct InvEntry {
    list: String,
    fields: HashMap<String, String>,
    batches: Vec<Batch>,
    ledgers: Vec<String>,
}

#[derive(Default)]
struct Obj {
    kind: String,
    depth: usize,
    attrs: HashMap<String, String>,
    fields: HashMap<String, String>,
    lines: Vec<(String, i64)>,
    bills: Vec<SrcBill>,
    inventory: Vec<InvEntry>,
    batches: Vec<Batch>,
    /// (GSTRATEDUTYHEAD, GSTRATE) pairs from GST details.
    rate_heads: Vec<(String, String)>,
}

/// An open `*.LIST` element inside an object, with its direct child values and whatever
/// its child lists contributed.
struct Frame {
    depth: usize,
    list: String,
    f: HashMap<String, String>,
    bills: Vec<(String, String, i64, Option<String>)>,
    batches: Vec<Batch>,
    ledgers: Vec<String>,
}

fn attrs_of(e: &BytesStart) -> HashMap<String, String> {
    e.attributes()
        .flatten()
        .map(|a| {
            let k = String::from_utf8_lossy(a.key.as_ref()).to_ascii_uppercase();
            let v = a
                .unescape_value()
                .map(|v| v.into_owned())
                .unwrap_or_default();
            (k, clean(&v))
        })
        .collect()
}

const OBJECTS: [&str; 7] = [
    "GROUP",
    "LEDGER",
    "VOUCHER",
    "UNIT",
    "STOCKGROUP",
    "GODOWN",
    "STOCKITEM",
];

pub fn parse(xml: &str, source: &str) -> Result<SourceData, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut out = SourceData {
        source: source.to_string(),
        ..Default::default()
    };
    let mut path: Vec<String> = Vec::new();
    let mut obj: Option<Obj> = None;
    let mut frames: Vec<Frame> = Vec::new();
    let mut unsupported: BTreeMap<String, usize> = BTreeMap::new();
    let mut saw_envelope = false;

    loop {
        let ev = reader
            .read_event()
            .map_err(|e| format!("XML error at byte {}: {e}", reader.buffer_position()))?;
        match ev {
            Event::Start(e) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_ascii_uppercase();
                saw_envelope |= name == "ENVELOPE";
                if path.last().map(|p| p == "TALLYMESSAGE").unwrap_or(false) {
                    if OBJECTS.contains(&name.as_str()) {
                        obj = Some(Obj {
                            kind: name.clone(),
                            depth: path.len() + 1,
                            attrs: attrs_of(&e),
                            ..Default::default()
                        });
                    } else {
                        *unsupported.entry(name.clone()).or_default() += 1;
                    }
                } else if obj.is_some() && name.ends_with(".LIST") {
                    frames.push(Frame {
                        depth: path.len() + 1,
                        list: name.clone(),
                        f: HashMap::new(),
                        bills: vec![],
                        batches: vec![],
                        ledgers: vec![],
                    });
                }
                path.push(name);
            }
            Event::Text(t) => {
                let text = clean(
                    &t.unescape()
                        .map(|c| c.into_owned())
                        .unwrap_or_else(|_| String::from_utf8_lossy(&t).into_owned()),
                );
                let Some(o) = obj.as_mut() else { continue };
                let Some(tag) = path.last().cloned() else {
                    continue;
                };
                let depth = path.len();
                // HSN can sit deep inside GST details; take the first one anywhere.
                if tag == "HSNCODE" && !text.is_empty() {
                    o.fields.entry("HSNCODE".into()).or_insert(text.clone());
                }
                // The object's own name may be nested in NAME.LIST.
                if tag == "NAME"
                    && !o.fields.contains_key("NAME")
                    && frames.last().map(|f| f.list == "NAME.LIST").unwrap_or(true)
                {
                    o.fields.insert("NAME".into(), text.clone());
                }
                if let Some(f) = frames.last_mut().filter(|f| f.depth + 1 == depth) {
                    f.f.entry(tag).or_insert(text);
                } else if depth == o.depth + 1 {
                    o.fields.entry(tag).or_insert(text);
                }
            }
            Event::End(_) => {
                let depth = path.len();
                if let Some(f) = frames.pop_if(|f| f.depth == depth) {
                    close_frame(f, &mut frames, obj.as_mut(), &mut out.warnings);
                }
                if obj.as_ref().map(|o| o.depth == depth).unwrap_or(false) {
                    finish(obj.take().unwrap(), &mut out);
                }
                path.pop();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !saw_envelope {
        return Err("Not a Tally XML export: no <ENVELOPE> element found".into());
    }
    out.unsupported = unsupported.into_iter().collect();
    Ok(out)
}

/// Decide what a closed list was and hand its data to the parent list or the object.
fn close_frame(f: Frame, frames: &mut [Frame], obj: Option<&mut Obj>, warnings: &mut Vec<String>) {
    let Some(o) = obj else { return };
    let get = |k: &str| f.f.get(k).cloned().filter(|v| !v.is_empty());
    if let (Some(head), Some(rate)) = (get("GSTRATEDUTYHEAD"), get("GSTRATE")) {
        o.rate_heads.push((head, rate));
        return;
    }
    if f.f.contains_key("STOCKITEMNAME") {
        o.inventory.push(InvEntry {
            list: f.list,
            fields: f.f,
            batches: f.batches,
            ledgers: f.ledgers,
        });
        return;
    }
    if let (Some(l), Some(a)) = (get("LEDGERNAME"), get("AMOUNT")) {
        match tally_amount(&a) {
            Ok(p) if p != 0 => {
                o.lines.push((l.clone(), p));
                let line = o.lines.len() - 1;
                for (t, n, amt, due) in f.bills {
                    o.bills.push(SrcBill {
                        line,
                        ref_type: t,
                        name: n,
                        amount: amt,
                        due_date: due,
                    });
                }
                // Accounting allocation inside an inventory entry: remember its ledger.
                if let Some(parent) = frames.last_mut() {
                    parent.ledgers.push(l);
                }
            }
            Ok(_) => {}
            Err(e) => warnings.push(format!("Skipped amount '{a}' on ledger '{l}': {e}")),
        }
        return;
    }
    if let (Some(t), Some(a)) = (get("BILLTYPE"), get("AMOUNT")) {
        if let (Ok(p), Some(parent)) = (tally_amount(&a), frames.last_mut()) {
            let due = get("BILLCREDITPERIOD")
                .or(get("BILLDUEDATE"))
                .as_deref()
                .and_then(tally_date);
            parent
                .bills
                .push((t, get("NAME").unwrap_or_default(), p, due));
        }
        return;
    }
    if f.f.contains_key("GODOWNNAME") || f.list == "BATCHALLOCATIONS.LIST" {
        let batch = Batch {
            godown: get("GODOWNNAME"),
            qty: get("ACTUALQTY")
                .or(get("BILLEDQTY"))
                .or(get("OPENINGBALANCE")),
            amount: get("AMOUNT").or(get("OPENINGVALUE")),
        };
        match frames.last_mut() {
            Some(parent) => parent.batches.push(batch),
            None => o.batches.push(batch),
        }
    }
}

fn yes(v: Option<&String>) -> bool {
    v.map(|s| s.eq_ignore_ascii_case("yes")).unwrap_or(false)
}

/// Positive paise from a Tally value text (stock values are signed like ledger balances).
fn abs_amount(s: Option<&String>) -> Option<i64> {
    s.filter(|v| !v.is_empty())
        .and_then(|v| tally_amount(v).ok())
        .map(i64::abs)
}

fn finish(o: Obj, out: &mut SourceData) {
    let name = o
        .attrs
        .get("NAME")
        .or(o.fields.get("NAME"))
        .cloned()
        .unwrap_or_default();
    let parent = o
        .fields
        .get("PARENT")
        .cloned()
        .filter(|p| !p.is_empty() && p != "Primary");
    match o.kind.as_str() {
        "GROUP" if !name.is_empty() => out.groups.push(SrcGroup { name, parent }),
        "STOCKGROUP" if !name.is_empty() => out.stock_groups.push(SrcNode { name, parent }),
        "GODOWN" if !name.is_empty() => out.godowns.push(SrcNode { name, parent }),
        "UNIT" if !name.is_empty() => out.units.push(SrcUnit {
            name: o.fields.get("ORIGINALNAME").cloned().unwrap_or_default(),
            decimals: o
                .fields
                .get("DECIMALPLACES")
                .and_then(|d| d.trim().parse().ok())
                .unwrap_or(0)
                .clamp(0, 3),
            uqc: o
                .fields
                .get("GSTREPUOM")
                .map(|u| {
                    u.split('-')
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_ascii_uppercase()
                })
                .filter(|u| u.len() == 3)
                .unwrap_or_default(),
            compound: o
                .fields
                .get("ISSIMPLEUNIT")
                .map(|v| v.eq_ignore_ascii_case("no"))
                .unwrap_or(false),
            symbol: name,
        }),
        "STOCKITEM" if !name.is_empty() => {
            let qty = |k: &str, out: &mut SourceData| match o
                .fields
                .get(k)
                .filter(|v| !v.is_empty())
            {
                None => None,
                Some(v) => match tally_qty(v) {
                    Ok((q, compound)) => {
                        if compound {
                            out.warnings.push(format!("Stock item '{name}': compound quantity '{v}' simplified to its first figure"));
                        }
                        Some(q)
                    }
                    Err(e) => {
                        out.warnings
                            .push(format!("Stock item '{name}': bad {k}: {e}"));
                        None
                    }
                },
            };
            let opening_qty = qty("OPENINGBALANCE", out).unwrap_or(0);
            let closing_qty = qty("CLOSINGBALANCE", out);
            for b in &o.batches {
                if let Some(g) = b
                    .godown
                    .as_deref()
                    .filter(|g| !g.eq_ignore_ascii_case("Main Location"))
                {
                    out.warnings.push(format!("Stock item '{name}': opening stock in godown '{g}' is imported into Main Location"));
                }
            }
            let gst_rate_bp = o
                .rate_heads
                .iter()
                .find(|(h, _)| {
                    h.to_lowercase().contains("integrated") || h.eq_ignore_ascii_case("IGST")
                })
                .and_then(|(_, r)| parse_amount(r.trim()).ok());
            out.stock_items.push(SrcItem {
                group: parent,
                unit: o.fields.get("BASEUNITS").cloned().unwrap_or_default(),
                hsn: o
                    .fields
                    .get("HSNCODE")
                    .cloned()
                    .unwrap_or_default()
                    .chars()
                    .filter(|c| c.is_ascii_digit())
                    .collect(),
                gst_rate_bp,
                costing: o.fields.get("COSTINGMETHOD").cloned().unwrap_or_default(),
                opening_qty,
                opening_value: abs_amount(o.fields.get("OPENINGVALUE")).unwrap_or(0),
                closing_qty,
                closing_value: abs_amount(o.fields.get("CLOSINGVALUE")),
                name,
            });
        }
        "LEDGER" if !name.is_empty() => {
            let mut amt = |k: &str| match o.fields.get(k) {
                Some(s) if !s.is_empty() => match tally_amount(s) {
                    Ok(v) => Some(v),
                    Err(e) => {
                        out.warnings
                            .push(format!("Ledger '{name}': bad {k} '{s}': {e}"));
                        None
                    }
                },
                _ => None,
            };
            let opening = amt("OPENINGBALANCE").unwrap_or(0);
            let closing = amt("CLOSINGBALANCE");
            out.ledgers.push(SrcLedger {
                parent: parent.unwrap_or_default(),
                opening,
                closing,
                gstin: o
                    .fields
                    .get("PARTYGSTIN")
                    .or(o.fields.get("GSTIN"))
                    .cloned()
                    .filter(|s| !s.is_empty()),
                state: o
                    .fields
                    .get("LEDSTATENAME")
                    .or(o.fields.get("STATENAME"))
                    .cloned()
                    .filter(|s| !s.is_empty()),
                name,
            });
        }
        "VOUCHER" => {
            let vtype = o
                .fields
                .get("VOUCHERTYPENAME")
                .or(o.attrs.get("VCHTYPE"))
                .cloned()
                .unwrap_or_default();
            let Some(date) = o.fields.get("DATE").and_then(|d| tally_date(d)) else {
                out.warnings
                    .push(format!("Skipped {vtype} voucher without a valid DATE"));
                return;
            };
            let number = o.fields.get("VOUCHERNUMBER").cloned().unwrap_or_default();
            let label = format!("{vtype} {number} dated {date}");
            let mut stock = Vec::new();
            for e in &o.inventory {
                let item = e.fields.get("STOCKITEMNAME").cloned().unwrap_or_default();
                let inward = if e.list.contains("INVENTORYENTRIESIN") {
                    true
                } else if e.list.contains("INVENTORYENTRIESOUT") {
                    false
                } else {
                    yes(e.fields.get("ISDEEMEDPOSITIVE"))
                };
                let sign = if inward { 1 } else { -1 };
                let rate = match e.fields.get("RATE").map(|r| tally_rate(r)).transpose() {
                    Ok(r) => r.unwrap_or(0),
                    Err(err) => {
                        out.warnings.push(format!("{label}: {item}: {err}"));
                        0
                    }
                };
                let ledger = e.ledgers.first().cloned();
                let parse_q = |s: Option<&String>, out: &mut SourceData| -> Option<i64> {
                    let s = s.filter(|v| !v.is_empty())?;
                    match tally_qty(s) {
                        Ok((q, compound)) => {
                            if compound {
                                out.warnings.push(format!(
                                    "{label}: {item}: compound quantity '{s}' simplified"
                                ));
                            }
                            Some(q.abs())
                        }
                        Err(err) => {
                            out.warnings.push(format!("{label}: {item}: {err}"));
                            None
                        }
                    }
                };
                let batches: Vec<&Batch> = e.batches.iter().filter(|b| b.qty.is_some()).collect();
                if batches.is_empty() {
                    if let Some(q) =
                        parse_q(e.fields.get("ACTUALQTY").or(e.fields.get("BILLEDQTY")), out)
                    {
                        let amount = abs_amount(e.fields.get("AMOUNT")).unwrap_or(0);
                        stock.push(SrcStock {
                            item: item.clone(),
                            godown: None,
                            qty: sign * q,
                            rate,
                            amount,
                            ledger: ledger.clone(),
                        });
                    }
                } else {
                    // One line per godown/batch allocation.
                    for b in batches {
                        if let Some(q) = parse_q(b.qty.as_ref(), out) {
                            let amount = abs_amount(b.amount.as_ref()).unwrap_or_else(|| {
                                techomato_engine::inventory::line_amount(q, rate)
                            });
                            stock.push(SrcStock {
                                item: item.clone(),
                                godown: b.godown.clone(),
                                qty: sign * q,
                                rate,
                                amount,
                                ledger: ledger.clone(),
                            });
                        }
                    }
                }
            }
            out.vouchers.push(SrcVoucher {
                voucher_type: vtype,
                date,
                number,
                narration: o.fields.get("NARRATION").cloned().unwrap_or_default(),
                party: o
                    .fields
                    .get("PARTYLEDGERNAME")
                    .cloned()
                    .filter(|s| !s.is_empty()),
                cancelled: yes(o.fields.get("ISCANCELLED")),
                optional: yes(o.fields.get("ISOPTIONAL")),
                lines: o.lines,
                bills: o.bills,
                stock,
            });
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = include_str!("../tests/fixtures/tally_sample.xml");

    #[test]
    fn parses_masters_and_vouchers() {
        let d = parse(SAMPLE, "sample").unwrap();
        assert_eq!(d.groups.len(), 1);
        assert_eq!(d.groups[0].parent.as_deref(), Some("Indirect Expenses"));
        let cash = d.ledgers.iter().find(|l| l.name == "Cash").unwrap();
        assert_eq!(cash.opening, 5_000_000); // Tally -50000.00 = Dr
        let cap = d
            .ledgers
            .iter()
            .find(|l| l.name == "Owner Capital")
            .unwrap();
        assert_eq!(cap.opening, -5_000_000);
        assert_eq!(cap.parent, "Capital Account");
        assert_eq!(d.vouchers.len(), 4);
        let sj = &d.vouchers[3];
        assert_eq!(
            sj.stock
                .iter()
                .map(|s| (s.godown.as_deref(), s.qty))
                .collect::<Vec<_>>(),
            vec![
                (Some("Main Location"), -10_000),
                (Some("Shop Floor"), 10_000)
            ]
        );
        let sale = &d.vouchers[1];
        assert_eq!(sale.date, "2024-04-05");
        // item-invoice: sales ledger amount sits inside ACCOUNTINGALLOCATIONS.LIST
        assert_eq!(sale.lines.iter().map(|l| l.1).sum::<i64>(), 0);
        assert!(sale.lines.contains(&("Sales".into(), -1_000_000)));
        assert!(d.vouchers[2].cancelled);
        let b = &sale.bills[0];
        assert_eq!(
            (b.ref_type.as_str(), b.name.as_str(), b.amount),
            ("New Ref", "S-1", 1_000_000)
        );
        assert_eq!(sale.lines[b.line].0, "Acme Traders");
        assert!(d.unsupported.is_empty(), "{:?}", d.unsupported);
    }

    #[test]
    fn parses_inventory_masters_and_item_lines() {
        let d = parse(SAMPLE, "sample").unwrap();
        assert_eq!(d.units.len(), 1);
        let u = &d.units[0];
        assert_eq!(
            (
                u.symbol.as_str(),
                u.name.as_str(),
                u.decimals,
                u.uqc.as_str(),
                u.compound
            ),
            ("Nos", "Numbers", 0, "NOS", false)
        );
        assert_eq!(d.stock_groups[0].name, "Finished Goods");
        assert_eq!(d.godowns[0].name, "Shop Floor");
        let w = &d.stock_items[0];
        assert_eq!(
            (
                w.name.as_str(),
                w.group.as_deref(),
                w.unit.as_str(),
                w.hsn.as_str()
            ),
            ("Widget", Some("Finished Goods"), "Nos", "8471")
        );
        assert_eq!(w.gst_rate_bp, Some(1800));
        assert_eq!((w.opening_qty, w.opening_value), (20_000, 200_000));
        assert_eq!(
            (w.closing_qty, w.closing_value),
            (Some(15_000), Some(150_000))
        );
        // Sale: 5 Nos out of Shop Floor @ 2,000 = 10,000, booked to Sales.
        let sale = &d.vouchers[1];
        assert_eq!(
            sale.stock,
            vec![SrcStock {
                item: "Widget".into(),
                godown: Some("Shop Floor".into()),
                qty: -5_000,
                rate: 200_000,
                amount: 1_000_000,
                ledger: Some("Sales".into()),
            }]
        );
    }

    #[test]
    fn merging_files_keeps_every_section() {
        let mut all = SourceData::default();
        all.merge(parse(SAMPLE, "a.xml").unwrap());
        all.merge(parse(SAMPLE, "b.xml").unwrap());
        assert_eq!(all.source, "a.xml; b.xml");
        assert_eq!(
            (
                all.ledgers.len(),
                all.stock_items.len(),
                all.units.len(),
                all.godowns.len(),
                all.vouchers.len()
            ),
            (10, 2, 2, 2, 8)
        );
    }

    #[test]
    fn quantities_and_rates() {
        assert_eq!(tally_qty(" 5 Nos").unwrap(), (5_000, false));
        assert_eq!(tally_qty("2.500 Kg").unwrap(), (2_500, false));
        assert_eq!(tally_qty("1 Box 2 Nos").unwrap(), (1_000, true));
        assert!(tally_qty("Nos").is_err());
        assert_eq!(tally_rate("100.00/Nos").unwrap(), 10_000);
        assert_eq!(tally_rate("12.3456/Kg").unwrap(), 1_235);
    }

    #[test]
    fn decodes_utf16_le() {
        let mut bytes = vec![0xFF, 0xFE];
        for u in "<ENVELOPE/>".encode_utf16() {
            bytes.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(decode(&bytes), "<ENVELOPE/>");
    }

    #[test]
    fn rejects_non_tally_xml() {
        assert!(parse("<root/>", "x").is_err());
    }
}
