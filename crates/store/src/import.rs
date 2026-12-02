//! Import engine for the canonical migration model: dry-run plan, transactional
//! commit, and post-import reconciliation. Re-running an import is safe: masters are
//! matched by name and vouchers by source reference, so nothing is duplicated.
use crate::masters::Group;
use crate::vouchers::{insert_bills, insert_lines, LineBills};
use crate::{Company, Perm, Result};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use techomato_engine::bills::{self, Allocation, RefType};
use techomato_engine::gst;
use techomato_engine::voucher::{validate_balanced, BaseType, Line};
use techomato_migration::model::{SourceData, SrcNode, SrcVoucher};

#[derive(Debug, Clone, Default, Serialize)]
pub struct ImportPlan {
    pub groups_new: usize,
    pub groups_existing: usize,
    pub ledgers_new: usize,
    pub ledgers_existing: usize,
    pub vouchers_valid: usize,
    pub vouchers_duplicate: usize,
    pub vouchers_skipped_cancelled: usize,
    pub voucher_types_new: Vec<String>,
    pub financial_years: Vec<String>,
    pub gst_parties: usize,
    pub units_new: usize,
    pub stock_groups_new: usize,
    pub godowns_new: usize,
    pub items_new: usize,
    pub items_existing: usize,
    /// Item lines in the vouchers that will be imported.
    pub stock_lines: usize,
    pub unsupported: Vec<(String, usize)>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Mismatch {
    pub ledger: String,
    pub source_closing: i64,
    pub imported_closing: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct StockMismatch {
    pub item: String,
    pub source_qty: i64,
    pub imported_qty: i64,
    /// Present when the source reported a closing value.
    pub source_value: Option<i64>,
    pub imported_value: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportReport {
    pub plan: ImportPlan,
    pub vouchers_imported: usize,
    pub ledgers_verified: usize,
    pub mismatches: Vec<Mismatch>,
    pub items_verified: usize,
    /// Items whose closing quantity differs (always a discrepancy).
    pub stock_mismatches: Vec<StockMismatch>,
    /// Items whose quantity matches but value differs (valuation method/rounding; review).
    pub value_differences: Vec<StockMismatch>,
    /// "reconciled" | "discrepancies" | "unverified"
    pub status: String,
    pub message: String,
}

/// Map Tally bill allocations to validated per-line allocations. Lines whose bills don't
/// add up to the line amount are imported without bills (reported as warnings).
fn line_bills(v: &SrcVoucher) -> (Vec<LineBills>, Vec<String>) {
    let mut out: Vec<LineBills> = Vec::new();
    let mut warnings = Vec::new();
    for b in &v.bills {
        let ref_type = match b.ref_type.to_lowercase().as_str() {
            "new ref" => RefType::New,
            "agst ref" => RefType::Agst,
            "advance" => RefType::Advance,
            _ => RefType::OnAccount,
        };
        let a = Allocation {
            ref_type,
            name: b.name.clone(),
            amount: b.amount,
            due_date: b.due_date.clone(),
        };
        match out.iter_mut().find(|l| l.line == b.line) {
            Some(l) => l.allocations.push(a),
            None => out.push(LineBills {
                line: b.line,
                allocations: vec![a],
            }),
        }
    }
    out.retain(|lb| {
        let amount = v.lines.get(lb.line).map(|l| l.1).unwrap_or(0);
        match bills::validate(amount, &lb.allocations) {
            Ok(()) => true,
            Err(e) => {
                warnings.push(format!(
                    "{} {} dated {}: bill-wise details dropped: {e}",
                    v.voucher_type, v.number, v.date
                ));
                false
            }
        }
    });
    (out, warnings)
}

fn source_ref(v: &SrcVoucher) -> String {
    format!("tally:{}:{}:{}", v.voucher_type, v.number, v.date)
}

/// Indian financial year (April-March) label for a date.
fn fy_label(date: &str) -> String {
    let y: i32 = date[..4].parse().unwrap_or(0);
    let m: u32 = date[5..7].parse().unwrap_or(1);
    let start = if m >= 4 { y } else { y - 1 };
    format!("{start}-{:02}", (start + 1) % 100)
}

fn guess_base(name: &str) -> BaseType {
    if let Some(b) = BaseType::from_name(name) {
        return b;
    }
    let n = name.to_lowercase();
    [
        ("credit note", BaseType::CreditNote),
        ("debit note", BaseType::DebitNote),
        ("sales", BaseType::Sales),
        ("purchase", BaseType::Purchase),
        ("payment", BaseType::Payment),
        ("receipt", BaseType::Receipt),
        ("contra", BaseType::Contra),
        ("memo", BaseType::Memorandum),
        // Inventory-only vouchers move stock without accounting entries.
        ("stock journal", BaseType::StockJournal),
        ("manufactur", BaseType::StockJournal),
        ("delivery note", BaseType::StockJournal),
        ("receipt note", BaseType::StockJournal),
        ("material", BaseType::StockJournal),
        ("rejection", BaseType::StockJournal),
    ]
    .into_iter()
    .find(|(k, _)| n.contains(k))
    .map(|(_, b)| b)
    .unwrap_or(BaseType::Journal)
}

/// Order tree masters so parents come first. Unknown parents become primary (warned).
fn order_nodes(
    nodes: &[SrcNode],
    existing: &HashSet<String>,
    kind: &str,
    warnings: &mut Vec<String>,
) -> Vec<(String, Option<String>)> {
    let mut known = existing.clone();
    let mut pending: Vec<&SrcNode> = nodes
        .iter()
        .filter(|n| !known.contains(&n.name.to_lowercase()))
        .collect();
    let mut out = Vec::new();
    while !pending.is_empty() {
        let before = pending.len();
        pending.retain(|n| match &n.parent {
            Some(p) if !known.contains(&p.to_lowercase()) => true,
            parent => {
                known.insert(n.name.to_lowercase());
                out.push((n.name.clone(), parent.clone()));
                false
            }
        });
        if pending.len() == before {
            for n in pending.drain(..) {
                warnings.push(format!(
                    "{kind} '{}': parent '{}' not found; created at the top level",
                    n.name,
                    n.parent.clone().unwrap_or_default()
                ));
                known.insert(n.name.to_lowercase());
                out.push((n.name.clone(), None));
            }
        }
    }
    out
}

fn costing(method: &str, item: &str, warnings: &mut Vec<String>) -> &'static str {
    let m = method.to_lowercase();
    if m.contains("fifo") {
        "FIFO"
    } else {
        if !m.is_empty() && !m.contains("avg") && !m.contains("average") {
            warnings.push(format!("Stock item '{item}': costing method '{method}' is not supported; average cost used"));
        }
        "Avg"
    }
}

struct Resolved {
    /// Groups in creation order: (name, parent name or None for unknown primary).
    new_groups: Vec<(String, Option<String>)>,
    new_stock_groups: Vec<(String, Option<String>)>,
    new_godowns: Vec<(String, Option<String>)>,
    new_units: Vec<usize>,
    new_items: Vec<usize>,
    valid_vouchers: Vec<usize>,
    plan: ImportPlan,
}

impl Company {
    async fn resolve(&self, src: &SourceData) -> Result<Resolved> {
        let mut plan = ImportPlan {
            unsupported: src.unsupported.clone(),
            warnings: src.warnings.clone(),
            ..Default::default()
        };
        let groups: Vec<Group> = self.groups().await?;
        let mut known: HashSet<String> = groups.iter().map(|g| g.name.to_lowercase()).collect();
        // Order source groups so parents come first.
        let mut pending: Vec<_> = src
            .groups
            .iter()
            .filter(|g| {
                let exists = known.contains(&g.name.to_lowercase());
                if exists {
                    plan.groups_existing += 1;
                }
                !exists
            })
            .collect();
        let mut new_groups = Vec::new();
        while !pending.is_empty() {
            let before = pending.len();
            pending.retain(|g| match &g.parent {
                Some(p) if known.contains(&p.to_lowercase()) => {
                    known.insert(g.name.to_lowercase());
                    new_groups.push((g.name.clone(), Some(p.clone())));
                    false
                }
                Some(_) => true,
                None => {
                    plan.warnings.push(format!("Primary group '{}' has no equivalent; it will be created under Suspense A/c", g.name));
                    known.insert(g.name.to_lowercase());
                    new_groups.push((g.name.clone(), None));
                    false
                }
            });
            if pending.len() == before {
                for g in &pending {
                    plan.errors.push(format!(
                        "Group '{}': parent '{}' not found",
                        g.name,
                        g.parent.clone().unwrap_or_default()
                    ));
                }
                break;
            }
        }
        plan.groups_new = new_groups.len();

        let existing_ledgers: HashMap<String, i64> = self
            .ledgers()
            .await?
            .into_iter()
            .map(|l| (l.name.to_lowercase(), l.opening))
            .collect();
        let mut ledger_names: HashSet<String> = existing_ledgers.keys().cloned().collect();
        for l in &src.ledgers {
            let key = l.name.to_lowercase();
            if let Some(op) = existing_ledgers.get(&key) {
                plan.ledgers_existing += 1;
                if *op != l.opening {
                    plan.warnings.push(format!("Ledger '{}' already exists with a different opening balance; existing value kept", l.name));
                }
            } else if !known.contains(&l.parent.to_lowercase()) {
                plan.errors.push(format!(
                    "Ledger '{}': group '{}' not found",
                    l.name, l.parent
                ));
            } else {
                plan.ledgers_new += 1;
                ledger_names.insert(key);
            }
            if let Some(g) = &l.gstin {
                plan.gst_parties += 1;
                if let Err(e) = gst::validate_gstin(g) {
                    plan.warnings
                        .push(format!("Ledger '{}': GSTIN {g} ignored: {e}", l.name));
                }
            }
        }

        // ---- inventory masters ----
        let lower = |v: Vec<String>| -> HashSet<String> {
            v.into_iter().map(|x| x.to_lowercase()).collect()
        };
        let mut unit_names = lower(self.units().await?.into_iter().map(|u| u.symbol).collect());
        let mut new_units = Vec::new();
        for (i, u) in src.units.iter().enumerate() {
            if u.compound {
                plan.warnings.push(format!(
                    "Unit '{}' is a compound unit; quantities are imported in its first unit only",
                    u.symbol
                ));
            }
            if unit_names.insert(u.symbol.to_lowercase()) {
                new_units.push(i);
            }
        }
        plan.units_new = new_units.len();
        let sg_existing = lower(
            self.stock_groups()
                .await?
                .into_iter()
                .map(|g| g.name)
                .collect(),
        );
        let new_stock_groups = order_nodes(
            &src.stock_groups,
            &sg_existing,
            "Stock group",
            &mut plan.warnings,
        );
        plan.stock_groups_new = new_stock_groups.len();
        let gd_existing = lower(self.godowns().await?.into_iter().map(|g| g.name).collect());
        let new_godowns = order_nodes(&src.godowns, &gd_existing, "Godown", &mut plan.warnings);
        plan.godowns_new = new_godowns.len();
        let mut godown_names: HashSet<String> = gd_existing;
        godown_names.extend(new_godowns.iter().map(|g| g.0.to_lowercase()));
        let mut sg_names = sg_existing;
        sg_names.extend(new_stock_groups.iter().map(|g| g.0.to_lowercase()));

        let existing_items: HashMap<String, (i64, i64)> = self
            .stock_items()
            .await?
            .into_iter()
            .map(|i| (i.name.to_lowercase(), (i.opening_qty, i.opening_value)))
            .collect();
        let mut item_names: HashSet<String> = existing_items.keys().cloned().collect();
        let mut new_items = Vec::new();
        for (i, it) in src.stock_items.iter().enumerate() {
            let key = it.name.to_lowercase();
            if let Some(op) = existing_items.get(&key) {
                plan.items_existing += 1;
                if *op != (it.opening_qty, it.opening_value) {
                    plan.warnings.push(format!("Stock item '{}' already exists with a different opening stock; existing value kept", it.name));
                }
            } else if !unit_names.contains(&it.unit.to_lowercase()) {
                plan.errors.push(format!(
                    "Stock item '{}': unit '{}' not found",
                    it.name, it.unit
                ));
            } else {
                if let Some(g) = it
                    .group
                    .as_ref()
                    .filter(|g| !sg_names.contains(&g.to_lowercase()))
                {
                    plan.warnings.push(format!(
                        "Stock item '{}': stock group '{g}' not found; imported without a group",
                        it.name
                    ));
                }
                if gst::validate_hsn(&it.hsn).is_err() {
                    plan.warnings.push(format!(
                        "Stock item '{}': HSN '{}' ignored (must be 2-8 digits)",
                        it.name, it.hsn
                    ));
                }
                item_names.insert(key);
                new_items.push(i);
            }
        }
        plan.items_new = new_items.len();

        let types: HashSet<String> = self
            .voucher_types()
            .await?
            .into_iter()
            .map(|t| t.name.to_lowercase())
            .collect();
        let existing_refs: HashSet<String> =
            sqlx::query_scalar("SELECT source_ref FROM vouchers WHERE source_ref IS NOT NULL")
                .fetch_all(&self.pool)
                .await?
                .into_iter()
                .collect();
        let mut seen_refs = HashSet::new();
        let mut fys = std::collections::BTreeSet::new();
        let mut valid = Vec::new();
        for (i, v) in src.vouchers.iter().enumerate() {
            let label = format!("{} {} dated {}", v.voucher_type, v.number, v.date);
            if v.cancelled {
                plan.vouchers_skipped_cancelled += 1;
                continue;
            }
            let r = source_ref(v);
            if existing_refs.contains(&r) || !seen_refs.insert(r) {
                plan.vouchers_duplicate += 1;
                continue;
            }
            if let Some(missing) = v
                .lines
                .iter()
                .find(|(n, _)| !ledger_names.contains(&n.to_lowercase()))
            {
                plan.errors
                    .push(format!("{label}: ledger '{}' not found", missing.0));
                continue;
            }
            let lines: Vec<Line> = v
                .lines
                .iter()
                .map(|(_, a)| Line {
                    ledger_id: 0,
                    amount: *a,
                })
                .collect();
            if v.voucher_type.to_lowercase().contains("physical stock") {
                plan.errors.push(format!("{label}: physical stock vouchers are not supported yet (enter the difference as a stock journal)"));
                continue;
            }
            // Inventory-only vouchers (stock journals, delivery/receipt notes) have no ledger lines.
            if !(lines.is_empty() && !v.stock.is_empty()) {
                if let Err(e) = validate_balanced(&lines) {
                    plan.errors.push(format!("{label}: {e}"));
                    continue;
                }
            }
            if let Some(s) = v
                .stock
                .iter()
                .find(|s| !item_names.contains(&s.item.to_lowercase()))
            {
                plan.errors
                    .push(format!("{label}: stock item '{}' not found", s.item));
                continue;
            }
            if let Some(g) = v
                .stock
                .iter()
                .filter_map(|s| s.godown.as_ref())
                .find(|g| !godown_names.contains(&g.to_lowercase()))
            {
                plan.errors.push(format!("{label}: godown '{g}' not found"));
                continue;
            }
            if let Some(l) = v
                .stock
                .iter()
                .filter_map(|s| s.ledger.as_ref())
                .find(|l| !ledger_names.contains(&l.to_lowercase()))
            {
                plan.errors
                    .push(format!("{label}: ledger '{l}' on an item line not found"));
                continue;
            }
            plan.stock_lines += v.stock.len();
            if !types.contains(&v.voucher_type.to_lowercase())
                && !plan.voucher_types_new.contains(&v.voucher_type)
            {
                plan.voucher_types_new.push(v.voucher_type.clone());
            }
            fys.insert(fy_label(&v.date));
            plan.warnings.extend(line_bills(v).1);
            valid.push(i);
        }
        plan.vouchers_valid = valid.len();
        plan.financial_years = fys.into_iter().collect();
        Ok(Resolved {
            new_groups,
            new_stock_groups,
            new_godowns,
            new_units,
            new_items,
            valid_vouchers: valid,
            plan,
        })
    }

    /// Dry run: validate and count without writing anything.
    pub async fn plan_import(&self, src: &SourceData) -> Result<ImportPlan> {
        self.require(Perm::Import)?;
        Ok(self.resolve(src).await?.plan)
    }

    /// Import valid records in one transaction (all-or-nothing), then reconcile.
    pub async fn import(&self, src: &SourceData) -> Result<ImportReport> {
        self.require(Perm::Import)?;
        let r = self.resolve(src).await?;
        let mut tx = self.pool.begin().await?;
        for (name, parent) in &r.new_groups {
            let parent = parent.clone().unwrap_or_else(|| "Suspense A/c".into());
            sqlx::query(
                "INSERT INTO account_groups (name,parent_id,nature,affects_gross_profit)
                 SELECT ?, id, nature, affects_gross_profit FROM account_groups WHERE name = ?",
            )
            .bind(name)
            .bind(&parent)
            .execute(&mut *tx)
            .await?;
        }
        for l in &src.ledgers {
            let gstin = l
                .gstin
                .clone()
                .filter(|g| gst::validate_gstin(g).is_ok())
                .unwrap_or_default();
            let state = if gstin.is_empty() {
                l.state
                    .as_deref()
                    .and_then(|s| gst::STATES.iter().find(|(_, n)| n.eq_ignore_ascii_case(s)))
                    .map(|(c, _)| c.to_string())
                    .unwrap_or_default()
            } else {
                gstin[..2].to_string()
            };
            sqlx::query(
                "WITH RECURSIVE parties(id) AS (
                    SELECT id FROM account_groups WHERE name IN ('Sundry Debtors','Sundry Creditors')
                    UNION SELECT g.id FROM account_groups g JOIN parties p ON g.parent_id = p.id)
                 INSERT INTO ledgers (name,group_id,opening,gstin,state_code,bill_wise)
                 SELECT ?, id, ?, ?, ?, id IN (SELECT id FROM parties) FROM account_groups WHERE name = ?
                 ON CONFLICT(name) DO NOTHING",
            )
            .bind(&l.name)
            .bind(l.opening)
            .bind(&gstin)
            .bind(&state)
            .bind(&l.parent)
            .execute(&mut *tx)
            .await?;
        }
        // ---- inventory masters ----
        for &i in &r.new_units {
            let u = &src.units[i];
            sqlx::query("INSERT INTO units (symbol, name, decimals, uqc) VALUES (?,?,?,?)")
                .bind(&u.symbol)
                .bind(&u.name)
                .bind(u.decimals)
                .bind(&u.uqc)
                .execute(&mut *tx)
                .await?;
        }
        for (table, nodes) in [
            ("stock_groups", &r.new_stock_groups),
            ("godowns", &r.new_godowns),
        ] {
            for (name, parent) in nodes {
                // `table` is one of two fixed names, never user input.
                sqlx::query(&format!("INSERT INTO {table} (name, parent_id) VALUES (?, (SELECT id FROM {table} WHERE name = ?))"))
                    .bind(name).bind(parent)
                    .execute(&mut *tx).await?;
            }
        }
        let mut warnings = Vec::new();
        for &i in &r.new_items {
            let it = &src.stock_items[i];
            let method = costing(&it.costing, &it.name, &mut warnings);
            let hsn = if gst::validate_hsn(&it.hsn).is_ok() {
                it.hsn.clone()
            } else {
                String::new()
            };
            sqlx::query(
                "INSERT INTO stock_items (name, group_id, unit_id, hsn, gst_rate_bp, valuation, opening_qty, opening_value)
                 VALUES (?, (SELECT id FROM stock_groups WHERE name = ?), (SELECT id FROM units WHERE symbol = ?), ?, ?, ?, ?, ?)",
            )
            .bind(&it.name).bind(&it.group).bind(&it.unit).bind(&hsn).bind(it.gst_rate_bp.unwrap_or(0).clamp(0, 10_000))
            .bind(method).bind(it.opening_qty).bind(it.opening_value)
            .execute(&mut *tx).await?;
        }
        let item_ids: HashMap<String, i64> =
            sqlx::query_as::<_, (String, i64)>("SELECT name, id FROM stock_items")
                .fetch_all(&mut *tx)
                .await?
                .into_iter()
                .map(|(n, id)| (n.to_lowercase(), id))
                .collect();
        let godown_ids: HashMap<String, i64> =
            sqlx::query_as::<_, (String, i64)>("SELECT name, id FROM godowns")
                .fetch_all(&mut *tx)
                .await?
                .into_iter()
                .map(|(n, id)| (n.to_lowercase(), id))
                .collect();

        for t in &r.plan.voucher_types_new {
            sqlx::query("INSERT INTO voucher_types (name, base_type) VALUES (?, ?)")
                .bind(t)
                .bind(guess_base(t).name())
                .execute(&mut *tx)
                .await?;
        }
        let ledger_ids: HashMap<String, i64> =
            sqlx::query_as::<_, (String, i64)>("SELECT name, id FROM ledgers")
                .fetch_all(&mut *tx)
                .await?
                .into_iter()
                .map(|(n, id)| (n.to_lowercase(), id))
                .collect();
        let type_ids: HashMap<String, (i64, String)> = sqlx::query_as::<_, (String, i64, String)>(
            "SELECT name, id, base_type FROM voucher_types",
        )
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .map(|(n, id, b)| (n.to_lowercase(), (id, b)))
        .collect();
        for &i in &r.valid_vouchers {
            let v = &src.vouchers[i];
            let (type_id, base) = &type_ids[&v.voucher_type.to_lowercase()];
            let in_books = !v.optional
                && BaseType::from_name(base)
                    .map(|b| b.affects_books())
                    .unwrap_or(true);
            let party = v
                .party
                .as_ref()
                .and_then(|p| ledger_ids.get(&p.to_lowercase()));
            let id = sqlx::query("INSERT INTO vouchers (voucher_type_id,number,date,narration,party_ledger_id,in_books,source_ref) VALUES (?,?,?,?,?,?,?)")
                .bind(type_id).bind(&v.number).bind(&v.date).bind(&v.narration).bind(party).bind(in_books).bind(source_ref(v))
                .execute(&mut *tx).await?.last_insert_rowid();
            let lines: Vec<Line> = v
                .lines
                .iter()
                .map(|(n, a)| Line {
                    ledger_id: ledger_ids[&n.to_lowercase()],
                    amount: *a,
                })
                .collect();
            insert_lines(&mut tx, id, &lines).await?;
            insert_bills(&mut tx, id, &lines, &line_bills(v).0).await?;
            for (n, s) in v.stock.iter().enumerate() {
                let godown = s
                    .godown
                    .as_ref()
                    .and_then(|g| godown_ids.get(&g.to_lowercase()))
                    .copied()
                    .unwrap_or(1);
                sqlx::query("INSERT INTO inventory_lines (voucher_id,line_no,item_id,godown_id,qty,rate,amount,ledger_id) VALUES (?,?,?,?,?,?,?,?)")
                    .bind(id).bind(n as i64).bind(item_ids[&s.item.to_lowercase()]).bind(godown).bind(s.qty).bind(s.rate).bind(s.amount)
                    .bind(s.ledger.as_ref().and_then(|l| ledger_ids.get(&l.to_lowercase())))
                    .execute(&mut *tx).await?;
            }
        }
        tx.commit().await?;
        let mut r = r;
        r.plan.warnings.extend(warnings);

        // Reconciliation against source-reported closing balances.
        let closing: HashMap<String, i64> = sqlx::query_as::<_, (String, i64)>(
            "SELECT l.name, l.opening + COALESCE((SELECT SUM(j.amount) FROM journal_lines j JOIN vouchers v ON v.id=j.voucher_id
               WHERE j.ledger_id=l.id AND v.cancelled=0 AND v.in_books=1),0) FROM ledgers l",
        ).fetch_all(&self.pool).await?.into_iter().map(|(n, c)| (n.to_lowercase(), c)).collect();
        let mut verified = 0;
        let mut mismatches = Vec::new();
        for l in src.ledgers.iter() {
            if let (Some(expected), Some(actual)) = (l.closing, closing.get(&l.name.to_lowercase()))
            {
                verified += 1;
                if expected != *actual {
                    mismatches.push(Mismatch {
                        ledger: l.name.clone(),
                        source_closing: expected,
                        imported_closing: *actual,
                    });
                }
            }
        }
        // Stock reconciliation against source closing quantities/values, as at the last voucher date.
        let as_of = match src.vouchers.iter().map(|v| v.date.clone()).max() {
            Some(d) => d,
            None => self.info().await?.books_from,
        };
        let vals = self.valuations(&as_of).await?;
        let mut items_verified = 0;
        let mut stock_mismatches = Vec::new();
        let mut value_differences = Vec::new();
        for it in &src.stock_items {
            let (Some(sq), Some(id)) = (it.closing_qty, item_ids.get(&it.name.to_lowercase()))
            else {
                continue;
            };
            let v = vals.get(id).copied().unwrap_or_default();
            items_verified += 1;
            let m = StockMismatch {
                item: it.name.clone(),
                source_qty: sq,
                imported_qty: v.qty,
                source_value: it.closing_value,
                imported_value: v.value,
            };
            if sq != v.qty {
                stock_mismatches.push(m);
            } else if it.closing_value.map(|sv| sv != v.value).unwrap_or(false) {
                value_differences.push(m);
            }
        }
        let verified_total = verified + items_verified;
        let (status, message) = if !mismatches.is_empty()
            || !stock_mismatches.is_empty()
            || !r.plan.errors.is_empty()
        {
            ("discrepancies", format!(
                "{} ledger balance mismatches, {} stock quantity mismatches and {} records not imported. Review before relying on these books.",
                mismatches.len(), stock_mismatches.len(), r.plan.errors.len()
            ))
        } else if verified_total == 0 {
            ("unverified", "Records imported, but the source had no closing balances to reconcile against. Compare the Trial Balance with Tally manually.".to_string())
        } else {
            (
                "reconciled",
                format!(
                    "{} match the source.{}",
                    [
                        (verified, "ledger closing balances"),
                        (items_verified, "stock closing quantities")
                    ]
                    .iter()
                    .filter(|(n, _)| *n > 0)
                    .map(|(n, what)| format!("All {n} {what}"))
                    .collect::<Vec<_>>()
                    .join(" and "),
                    if value_differences.is_empty() {
                        String::new()
                    } else {
                        format!(
                            " {} items differ in value only (valuation method/rounding) — review.",
                            value_differences.len()
                        )
                    }
                ),
            )
        };
        let report = ImportReport {
            vouchers_imported: r.valid_vouchers.len(),
            ledgers_verified: verified,
            mismatches,
            items_verified,
            stock_mismatches,
            value_differences,
            status: status.into(),
            message,
            plan: r.plan,
        };
        sqlx::query("INSERT INTO import_jobs (source,status,summary) VALUES (?,?,?)")
            .bind(&src.source)
            .bind(status)
            .bind(serde_json::to_string(&report).unwrap_or_default())
            .execute(&self.pool)
            .await?;
        self.audit(
            "import",
            "company",
            None,
            &format!("{} from {}", status, src.source),
        )
        .await?;
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fy_and_type_guessing() {
        assert_eq!(fy_label("2024-03-31"), "2023-24");
        assert_eq!(fy_label("2024-04-01"), "2024-25");
        assert_eq!(guess_base("GST Sales"), BaseType::Sales);
        assert_eq!(guess_base("Sales Return Credit Note"), BaseType::CreditNote);
        assert_eq!(guess_base("Adjustment"), BaseType::Journal);
        assert_eq!(guess_base("Stock Journal"), BaseType::StockJournal);
        assert_eq!(guess_base("Delivery Note"), BaseType::StockJournal);
        assert_eq!(guess_base("Manufacturing Journal"), BaseType::StockJournal);
    }
}
