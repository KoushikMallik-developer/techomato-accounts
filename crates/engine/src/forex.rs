//! Foreign-currency conversion. Amounts are integer minor units (cents); rates are
//! base-currency units per 1 major foreign unit, scaled by 10_000 (so 83.4521 = 834_521).

/// Base-currency paise for `fc_minor` units at `rate_e4`, half away from zero.
/// `decimals` is the foreign currency's minor-unit digits (2 for USD, 0 for JPY, 3 for KWD).
pub fn to_base_paise(fc_minor: i64, rate_e4: i64, decimals: u32) -> i64 {
    let num = fc_minor as i128 * rate_e4 as i128 * 100;
    let den = 10i128.pow(decimals) * 10_000;
    let q = num.abs() / den;
    let r = num.abs() % den;
    let mag = if r * 2 >= den { q + 1 } else { q };
    (if num < 0 { -mag } else { mag }) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_and_rounds_half_away() {
        assert_eq!(
            to_base_paise(10_000, 834_521, 2),
            834_521 * 100 * 100 / 10_000
        ); // USD 100 @ 83.4521 = 8,345.21
        assert_eq!(to_base_paise(10_000, 834_521, 2), 834_521);
        assert_eq!(to_base_paise(-10_000, 834_521, 2), -834_521);
        assert_eq!(to_base_paise(1, 835_000, 2), 84); // 0.01 USD @ 83.5 = 0.835 -> 0.84? 83.5 paise rounds to 84
        assert_eq!(to_base_paise(1, 834_999, 2), 83);
        assert_eq!(to_base_paise(1_000, 5_000, 0), 5_000 * 1_000 * 100 / 10_000); // JPY 1000 @ 0.5
        assert_eq!(to_base_paise(0, 834_521, 2), 0);
    }
}
