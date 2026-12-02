//! Money is held as integer paise (1/100 rupee). Signed: positive = Debit, negative = Credit.
//! Never use floats for money. Decimal is only used for rate multiplication and parsing.
use rust_decimal::{prelude::ToPrimitive, Decimal, RoundingStrategy};
use std::str::FromStr;

pub type Paise = i64;

/// Parse a user-entered amount like "1,234.5" into paise. Rejects more than 2 decimals.
pub fn parse_amount(s: &str) -> Result<Paise, String> {
    let clean: String = s
        .chars()
        .filter(|c| !matches!(c, ',' | ' ' | '₹'))
        .collect();
    if clean.is_empty() {
        return Ok(0);
    }
    let d = Decimal::from_str(&clean).map_err(|_| format!("'{s}' is not a valid amount"))?;
    if d.scale() > 2 && d.round_dp(2) != d {
        return Err(format!("'{s}' has more than 2 decimal places"));
    }
    (d * Decimal::from(100))
        .to_i64()
        .ok_or_else(|| format!("'{s}' is too large"))
}

/// Round a decimal rupee value to paise, half away from zero (GST rounding convention).
pub fn round_to_paise(rupees: Decimal) -> Paise {
    (rupees.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero) * Decimal::from(100))
        .to_i64()
        .expect("amount out of range")
}

pub fn to_decimal(p: Paise) -> Decimal {
    Decimal::new(p, 2)
}

/// "1234.50" style, sign preserved.
pub fn format_plain(p: Paise) -> String {
    to_decimal(p).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_amounts_exactly() {
        assert_eq!(parse_amount("1,234.50").unwrap(), 123_450);
        assert_eq!(parse_amount("0.1").unwrap(), 10);
        assert_eq!(parse_amount("-25000").unwrap(), -2_500_000);
        assert_eq!(parse_amount("").unwrap(), 0);
        assert_eq!(parse_amount("1.230").unwrap(), 123);
        assert!(parse_amount("1.234").is_err());
        assert!(parse_amount("abc").is_err());
    }

    #[test]
    fn rounds_half_away_from_zero() {
        assert_eq!(round_to_paise(Decimal::new(1005, 3)), 101); // 1.005 -> 1.01
        assert_eq!(round_to_paise(Decimal::new(-1005, 3)), -101);
        assert_eq!(format_plain(123_450), "1234.50");
    }
}
