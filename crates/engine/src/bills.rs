//! Bill-wise accounting: allocation of party lines to bills (New Ref / Agst Ref /
//! Advance / On Account), outstanding bills and ageing.
//! Invariant: for every ledger, the outstanding rows (including "On Account") sum to the
//! ledger's closing balance, so outstanding reports always reconcile with the books.
use crate::money::Paise;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RefType {
    New,
    Agst,
    Advance,
    OnAccount,
}

impl RefType {
    pub fn as_str(self) -> &'static str {
        match self {
            RefType::New => "New",
            RefType::Agst => "Agst",
            RefType::Advance => "Advance",
            RefType::OnAccount => "OnAccount",
        }
    }
    pub fn parse(s: &str) -> Option<RefType> {
        [
            RefType::New,
            RefType::Agst,
            RefType::Advance,
            RefType::OnAccount,
        ]
        .into_iter()
        .find(|r| r.as_str() == s)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Allocation {
    pub ref_type: RefType,
    /// Bill reference; ignored for On Account.
    #[serde(default)]
    pub name: String,
    /// Signed like the journal line (+ Dr / - Cr).
    pub amount: Paise,
    /// YYYY-MM-DD; for New Ref / Advance.
    #[serde(default)]
    pub due_date: Option<String>,
}

/// Allocations of one line must be non-zero, named (except On Account) and sum to the line.
pub fn validate(line_amount: Paise, allocs: &[Allocation]) -> Result<(), String> {
    if allocs.is_empty() {
        return Err("Bill-wise details are required".into());
    }
    for a in allocs {
        if a.amount == 0 {
            return Err("Bill allocations cannot be zero".into());
        }
        if a.ref_type != RefType::OnAccount && a.name.trim().is_empty() {
            return Err("Bill reference name is required".into());
        }
    }
    let sum: Paise = allocs.iter().map(|a| a.amount).sum();
    if sum != line_amount {
        return Err(format!(
            "Bill-wise details total {} but the ledger amount is {}",
            crate::money::format_plain(sum),
            crate::money::format_plain(line_amount)
        ));
    }
    Ok(())
}

/// A posted bill movement (one allocation, or a ledger's opening bill).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Movement {
    pub ledger_id: i64,
    pub name: String,
    pub ref_type: RefType,
    pub date: String,
    pub due_date: Option<String>,
    pub amount: Paise,
    pub voucher_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenBill {
    pub ledger_id: i64,
    /// Empty for the On Account row.
    pub name: String,
    pub date: String,
    pub due_date: Option<String>,
    /// Signed: + Dr pending / - Cr pending.
    pub pending: Paise,
    /// Voucher that raised the bill.
    pub voucher_id: Option<i64>,
    /// Days from bill date to `as_of`.
    pub age_days: i64,
    /// Days past due at `as_of` (0 if not yet due or no due date).
    pub overdue_days: i64,
}

/// Days since 1970-01-01 for a YYYY-MM-DD date (proleptic Gregorian).
pub fn day_number(iso: &str) -> Option<i64> {
    let y: i64 = iso.get(0..4)?.parse().ok()?;
    let m: i64 = iso.get(5..7)?.parse().ok()?;
    let d: i64 = iso.get(8..10)?.parse().ok()?;
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

fn days_between(from: &str, to: &str) -> i64 {
    match (day_number(from), day_number(to)) {
        (Some(a), Some(b)) => b - a,
        _ => 0,
    }
}

/// Pending bills per ledger as at `as_of`. `closings` are the ledgers' closing balances at
/// `as_of`; whatever is not explained by named bills becomes the "On Account" row.
pub fn outstanding(moves: &[Movement], closings: &[(i64, Paise)], as_of: &str) -> Vec<OpenBill> {
    // (ledger, lower-cased name) -> bill
    let mut bills: BTreeMap<(i64, String), OpenBill> = BTreeMap::new();
    let mut named_total: BTreeMap<i64, Paise> = BTreeMap::new();
    let mut sorted: Vec<&Movement> = moves
        .iter()
        .filter(|m| m.ref_type != RefType::OnAccount)
        .collect();
    sorted.sort_by(|a, b| a.date.cmp(&b.date));
    for m in sorted {
        *named_total.entry(m.ledger_id).or_default() += m.amount;
        let b = bills
            .entry((m.ledger_id, m.name.trim().to_lowercase()))
            .or_insert_with(|| OpenBill {
                ledger_id: m.ledger_id,
                name: m.name.trim().to_string(),
                date: m.date.clone(),
                due_date: None,
                pending: 0,
                voucher_id: m.voucher_id,
                age_days: 0,
                overdue_days: 0,
            });
        b.pending += m.amount;
        if matches!(m.ref_type, RefType::New | RefType::Advance) && b.due_date.is_none() {
            // The raising document defines the bill date and due date.
            b.date = m.date.clone();
            b.voucher_id = m.voucher_id;
            b.due_date = m.due_date.clone();
        }
    }
    let mut out: Vec<OpenBill> = bills.into_values().filter(|b| b.pending != 0).collect();
    for &(ledger_id, closing) in closings {
        let on_account = closing - named_total.get(&ledger_id).copied().unwrap_or(0);
        if on_account != 0 {
            out.push(OpenBill {
                ledger_id,
                name: String::new(),
                date: String::new(),
                due_date: None,
                pending: on_account,
                voucher_id: None,
                age_days: 0,
                overdue_days: 0,
            });
        }
    }
    for b in &mut out {
        if !b.date.is_empty() {
            b.age_days = days_between(&b.date, as_of).max(0);
            let due = b.due_date.as_deref().unwrap_or(&b.date);
            b.overdue_days = days_between(due, as_of).max(0);
        }
    }
    out.sort_by(|a, b| {
        (a.ledger_id, a.date.is_empty(), &a.date).cmp(&(b.ledger_id, b.date.is_empty(), &b.date))
    });
    out
}

/// Suggest allocations for a party line: settle the oldest opposite-sign bills first,
/// anything left over goes On Account.
pub fn suggest(open: &[OpenBill], amount: Paise) -> Vec<Allocation> {
    let mut remaining = amount;
    let mut out = Vec::new();
    for b in open
        .iter()
        .filter(|b| !b.name.is_empty() && b.pending.signum() == -amount.signum())
    {
        if remaining == 0 {
            break;
        }
        let take = remaining.abs().min(b.pending.abs());
        out.push(Allocation {
            ref_type: RefType::Agst,
            name: b.name.clone(),
            amount: amount.signum() * take,
            due_date: None,
        });
        remaining -= amount.signum() * take;
    }
    if remaining != 0 {
        out.push(Allocation {
            ref_type: RefType::OnAccount,
            name: String::new(),
            amount: remaining,
            due_date: None,
        });
    }
    out
}

/// Ageing bucket label by days.
pub fn bucket(days: i64) -> &'static str {
    match days {
        ..=30 => "0-30",
        31..=60 => "31-60",
        61..=90 => "61-90",
        91..=180 => "91-180",
        _ => "> 180",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mv(name: &str, t: RefType, date: &str, due: Option<&str>, amount: Paise) -> Movement {
        Movement {
            ledger_id: 1,
            name: name.into(),
            ref_type: t,
            date: date.into(),
            due_date: due.map(Into::into),
            amount,
            voucher_id: Some(9),
        }
    }

    #[test]
    fn day_numbers() {
        assert_eq!(day_number("1970-01-01"), Some(0));
        assert_eq!(days_between("2024-02-28", "2024-03-01"), 2); // leap year
        assert_eq!(days_between("2025-02-28", "2025-03-01"), 1);
    }

    #[test]
    fn validate_allocations() {
        let ok = [Allocation {
            ref_type: RefType::New,
            name: "S1".into(),
            amount: 100,
            due_date: None,
        }];
        assert!(validate(100, &ok).is_ok());
        assert!(validate(90, &ok).is_err());
        let unnamed = [Allocation {
            ref_type: RefType::Agst,
            name: " ".into(),
            amount: 100,
            due_date: None,
        }];
        assert!(validate(100, &unnamed).is_err());
        let onacc = [Allocation {
            ref_type: RefType::OnAccount,
            name: "".into(),
            amount: 100,
            due_date: None,
        }];
        assert!(validate(100, &onacc).is_ok());
    }

    #[test]
    fn partial_payments_and_on_account_reconcile_to_closing() {
        let moves = [
            mv("S1", RefType::New, "2024-04-01", Some("2024-04-30"), 10_000),
            mv("S2", RefType::New, "2024-05-01", None, 5_000),
            mv("S1", RefType::Agst, "2024-05-10", None, -4_000),
            mv("S2", RefType::Agst, "2024-05-10", None, -5_000),
        ];
        // closing includes an unallocated receipt of 1,000 Cr
        let closing = 10_000 + 5_000 - 9_000 - 1_000;
        let out = outstanding(&moves, &[(1, closing)], "2024-06-30");
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].name, "S1");
        assert_eq!(out[0].pending, 6_000);
        assert_eq!(out[0].overdue_days, 61);
        assert_eq!(out[0].age_days, 90);
        assert_eq!(out[1].name, "");
        assert_eq!(out[1].pending, -1_000);
        assert_eq!(out.iter().map(|b| b.pending).sum::<Paise>(), closing);
    }

    #[test]
    fn suggestion_settles_oldest_first() {
        let moves = [
            mv("A", RefType::New, "2024-04-01", None, 3_000),
            mv("B", RefType::New, "2024-04-05", None, 5_000),
        ];
        let open = outstanding(&moves, &[(1, 8_000)], "2024-04-30");
        let s = suggest(&open, -6_000);
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].name.as_str(), s[0].amount), ("A", -3_000));
        assert_eq!((s[1].name.as_str(), s[1].amount), ("B", -3_000));
        let over = suggest(&open, -9_000);
        assert_eq!(over.last().unwrap().ref_type, RefType::OnAccount);
        assert_eq!(over.last().unwrap().amount, -1_000);
        assert!(validate(-9_000, &over).is_ok());
    }

    #[test]
    fn buckets() {
        assert_eq!(bucket(0), "0-30");
        assert_eq!(bucket(45), "31-60");
        assert_eq!(bucket(400), "> 180");
    }
}
