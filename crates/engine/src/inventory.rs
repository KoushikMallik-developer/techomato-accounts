//! Inventory quantities and stock valuation.
//! Quantities are integer thousandths of a unit (3 decimals), so no floats anywhere.
//! Valuation follows the periodic model accountants use with Tally-style books: purchases
//! and sales post to their ledgers; closing stock is valued from movements and shown in
//! the Profit & Loss account and Balance Sheet.
use crate::money::{round_to_paise, Paise};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::str::FromStr;

/// Quantity in thousandths of a unit.
pub type Qty = i64;
pub const QTY_SCALE: i64 = 1000;

/// Parse "12.5" -> 12500. At most 3 decimals.
pub fn parse_qty(s: &str) -> Result<Qty, String> {
    let clean: String = s.chars().filter(|c| !matches!(c, ',' | ' ')).collect();
    if clean.is_empty() {
        return Ok(0);
    }
    let d = Decimal::from_str(&clean).map_err(|_| format!("'{s}' is not a valid quantity"))?;
    if d.round_dp(3) != d {
        return Err(format!("'{s}' has more than 3 decimal places"));
    }
    use rust_decimal::prelude::ToPrimitive;
    (d * Decimal::from(QTY_SCALE))
        .to_i64()
        .ok_or_else(|| format!("'{s}' is too large"))
}

/// "12.5" style display of a quantity (trailing zeros removed).
pub fn format_qty(q: Qty) -> String {
    let s = format!(
        "{}{}.{:03}",
        if q < 0 { "-" } else { "" },
        (q / QTY_SCALE).abs(),
        (q % QTY_SCALE).abs()
    );
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Value of `qty` at `rate` (paise per unit), rounded to paise.
pub fn line_amount(qty: Qty, rate: Paise) -> Paise {
    round_to_paise(Decimal::from(qty.abs()) * Decimal::from(rate) / Decimal::from(QTY_SCALE * 100))
}

/// round(a * b / c) where b is paise: exact decimal maths, rounded to paise.
fn mul_div(a: i64, b: i64, c: i64) -> Paise {
    if c == 0 {
        return 0;
    }
    round_to_paise(Decimal::from(a) * Decimal::from(b) / Decimal::from(c) / Decimal::from(100))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Method {
    /// Average cost: (opening value + inward value) / (opening qty + inward qty).
    Avg,
    /// First in, first out: closing stock is valued at the latest inward rates.
    Fifo,
}

impl Method {
    pub fn parse(s: &str) -> Option<Method> {
        match s {
            "Avg" => Some(Method::Avg),
            "FIFO" => Some(Method::Fifo),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Method::Avg => "Avg",
            Method::Fifo => "FIFO",
        }
    }
}

/// Net movement of one item in one voucher. `value` is the cost of inward stock
/// (ignored for outward movements, which are valued by the method).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Move {
    pub date: String,
    pub qty: Qty,
    pub value: Paise,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Valuation {
    pub qty: Qty,
    pub value: Paise,
}

/// Value an item's stock after `moves` (already filtered to the as-of date).
pub fn value(opening_qty: Qty, opening_value: Paise, moves: &[Move], method: Method) -> Valuation {
    let mut sorted: Vec<&Move> = moves.iter().collect();
    sorted.sort_by(|a, b| a.date.cmp(&b.date));
    let closing: Qty = opening_qty + sorted.iter().map(|m| m.qty).sum::<Qty>();
    let mut layers: Vec<(Qty, Paise)> = Vec::new();
    if opening_qty > 0 {
        layers.push((opening_qty, opening_value));
    }
    layers.extend(
        sorted
            .iter()
            .filter(|m| m.qty > 0)
            .map(|m| (m.qty, m.value)),
    );
    let in_qty: Qty = layers.iter().map(|l| l.0).sum();
    let in_val: Paise = layers.iter().map(|l| l.1).sum();
    // value = closing * (in_val / in_qty), computed in paise
    let avg = |q: Qty| mul_div(q, in_val, in_qty);
    let value = if closing <= 0 || method == Method::Avg {
        avg(closing)
    } else {
        let mut remaining = closing;
        let mut v: Paise = 0;
        for &(q, val) in layers.iter().rev() {
            if remaining == 0 {
                break;
            }
            let take = remaining.min(q);
            v += if take == q {
                val
            } else {
                mul_div(take, val, q)
            };
            remaining -= take;
        }
        v
    };
    Valuation {
        qty: closing,
        value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mv(date: &str, qty: Qty, value: Paise) -> Move {
        Move {
            date: date.into(),
            qty,
            value,
        }
    }

    #[test]
    fn quantities_and_amounts_are_exact() {
        assert_eq!(parse_qty("12.5").unwrap(), 12_500);
        assert_eq!(parse_qty("0.001").unwrap(), 1);
        assert_eq!(format_qty(12_500), "12.5");
        assert_eq!(format_qty(-1), "-0.001");
        assert_eq!(format_qty(5_000), "5");
        assert!(parse_qty("1.0001").is_err());
        assert_eq!(line_amount(2_500, 10_050), 25_125); // 2.5 x 100.50 = 251.25
        assert_eq!(line_amount(1, 1_000), 1); // 0.001 x 10.00 = 0.01
        assert_eq!(line_amount(-3_000, 1_000), 3_000);
    }

    #[test]
    fn average_cost() {
        // open 10 @ 100; buy 10 @ 120; sell 15 => 5 left @ avg 110 = 550
        let moves = [
            mv("2024-04-02", 10_000, 120_000),
            mv("2024-04-03", -15_000, 0),
        ];
        let v = value(10_000, 100_000, &moves, Method::Avg);
        assert_eq!(
            v,
            Valuation {
                qty: 5_000,
                value: 55_000
            }
        );
    }

    #[test]
    fn fifo_uses_latest_layers() {
        let moves = [
            mv("2024-04-02", 10_000, 120_000),
            mv("2024-04-03", -15_000, 0),
        ];
        let v = value(10_000, 100_000, &moves, Method::Fifo);
        assert_eq!(
            v,
            Valuation {
                qty: 5_000,
                value: 60_000
            }
        ); // 5 @ 120
           // spans two layers: buy 4 @ 130 after; closing 9 = 4@130 + 5@120 = 1120
        let moves2 = [
            moves[0].clone(),
            moves[1].clone(),
            mv("2024-04-04", 4_000, 52_000),
        ];
        assert_eq!(value(10_000, 100_000, &moves2, Method::Fifo).value, 112_000);
    }

    #[test]
    fn negative_and_empty_stock() {
        let v = value(
            0,
            0,
            &[mv("2024-04-01", 5_000, 50_000), mv("2024-04-02", -7_000, 0)],
            Method::Fifo,
        );
        assert_eq!(
            v,
            Valuation {
                qty: -2_000,
                value: -20_000
            }
        );
        assert_eq!(value(0, 0, &[], Method::Avg), Valuation::default());
        assert_eq!(
            value(0, 0, &[mv("2024-04-02", -1_000, 0)], Method::Avg),
            Valuation {
                qty: -1_000,
                value: 0
            }
        );
    }
}
