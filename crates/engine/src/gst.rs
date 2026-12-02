//! GST calculation, GSTIN validation and state codes.
//! Rates are never hardcoded here: every taxable line carries its own rate (basis points),
//! chosen by the user per transaction date. This module only does the arithmetic.
use crate::money::{round_to_paise, to_decimal, Paise};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaxSplit {
    pub cgst: Paise,
    pub sgst: Paise,
    pub igst: Paise,
    pub cess: Paise,
}

impl TaxSplit {
    pub fn total(&self) -> Paise {
        self.cgst + self.sgst + self.igst + self.cess
    }
}

fn pct(amount: Paise, bp: u32) -> Decimal {
    to_decimal(amount) * Decimal::from(bp) / Decimal::from(10_000)
}

/// Tax on a taxable value. `rate_bp` is the full GST rate in basis points (1800 = 18%).
/// Intra-state splits equally into CGST + SGST/UTGST, each rounded to paise independently
/// (as printed on an invoice); inter-state charges IGST.
pub fn compute(taxable: Paise, rate_bp: u32, cess_bp: u32, intra_state: bool) -> TaxSplit {
    let cess = round_to_paise(pct(taxable, cess_bp));
    if intra_state {
        let half = round_to_paise(pct(taxable, rate_bp) / Decimal::from(2));
        TaxSplit {
            cgst: half,
            sgst: half,
            igst: 0,
            cess,
        }
    } else {
        TaxSplit {
            cgst: 0,
            sgst: 0,
            igst: round_to_paise(pct(taxable, rate_bp)),
            cess,
        }
    }
}

/// Back out the taxable value from a tax-inclusive price.
pub fn taxable_from_inclusive(gross: Paise, rate_bp: u32, cess_bp: u32) -> Paise {
    let divisor = Decimal::from(10_000 + rate_bp + cess_bp) / Decimal::from(10_000);
    round_to_paise(to_decimal(gross) / divisor)
}

const GSTIN_CHARS: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// Validate GSTIN structure and its mod-36 check character.
pub fn validate_gstin(gstin: &str) -> Result<(), String> {
    let g = gstin.trim().to_ascii_uppercase();
    if g.len() != 15 {
        return Err("GSTIN must be 15 characters".into());
    }
    let b = g.as_bytes();
    if !b[..2].iter().all(u8::is_ascii_digit) || state_name(&g[..2]).is_none() {
        return Err("GSTIN must start with a valid 2-digit state code".into());
    }
    let pan_ok = b[2..7].iter().all(u8::is_ascii_uppercase)
        && b[7..11].iter().all(u8::is_ascii_digit)
        && b[11].is_ascii_uppercase();
    if !pan_ok {
        return Err("GSTIN characters 3-12 must be a valid PAN".into());
    }
    let mut sum = 0u32;
    for (i, c) in g[..14].chars().enumerate() {
        let v = GSTIN_CHARS
            .find(c)
            .ok_or("GSTIN contains an invalid character")? as u32;
        let p = v * if i % 2 == 0 { 1 } else { 2 };
        sum += p / 36 + p % 36;
    }
    let check = GSTIN_CHARS.as_bytes()[((36 - sum % 36) % 36) as usize];
    if b[14] != check {
        return Err("GSTIN check digit is wrong".into());
    }
    Ok(())
}

/// GST state codes (place-of-supply codes).
pub const STATES: &[(&str, &str)] = &[
    ("01", "Jammu and Kashmir"),
    ("02", "Himachal Pradesh"),
    ("03", "Punjab"),
    ("04", "Chandigarh"),
    ("05", "Uttarakhand"),
    ("06", "Haryana"),
    ("07", "Delhi"),
    ("08", "Rajasthan"),
    ("09", "Uttar Pradesh"),
    ("10", "Bihar"),
    ("11", "Sikkim"),
    ("12", "Arunachal Pradesh"),
    ("13", "Nagaland"),
    ("14", "Manipur"),
    ("15", "Mizoram"),
    ("16", "Tripura"),
    ("17", "Meghalaya"),
    ("18", "Assam"),
    ("19", "West Bengal"),
    ("20", "Jharkhand"),
    ("21", "Odisha"),
    ("22", "Chhattisgarh"),
    ("23", "Madhya Pradesh"),
    ("24", "Gujarat"),
    ("26", "Dadra and Nagar Haveli and Daman and Diu"),
    ("27", "Maharashtra"),
    ("29", "Karnataka"),
    ("30", "Goa"),
    ("31", "Lakshadweep"),
    ("32", "Kerala"),
    ("33", "Tamil Nadu"),
    ("34", "Puducherry"),
    ("35", "Andaman and Nicobar Islands"),
    ("36", "Telangana"),
    ("37", "Andhra Pradesh"),
    ("38", "Ladakh"),
    ("96", "Other Country"),
    ("97", "Other Territory"),
];

pub fn state_name(code: &str) -> Option<&'static str> {
    STATES.iter().find(|(c, _)| *c == code).map(|(_, n)| *n)
}

/// GST character of a supply line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaxNature {
    Taxable,
    Exempt,
    NilRated,
    /// Outside GST (e.g. petroleum, alcohol for human consumption).
    NonGst,
}

impl TaxNature {
    pub fn parse(s: &str) -> Option<TaxNature> {
        [
            TaxNature::Taxable,
            TaxNature::Exempt,
            TaxNature::NilRated,
            TaxNature::NonGst,
        ]
        .into_iter()
        .find(|n| n.as_str() == s)
    }
    pub fn as_str(self) -> &'static str {
        match self {
            TaxNature::Taxable => "Taxable",
            TaxNature::Exempt => "Exempt",
            TaxNature::NilRated => "NilRated",
            TaxNature::NonGst => "NonGst",
        }
    }
}

/// Invoice-level supply type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SupplyKind {
    #[default]
    Regular,
    /// Zero-rated export with payment of IGST.
    ExportWithTax,
    /// Zero-rated export under bond/LUT (no tax charged).
    ExportLut,
    SezWithTax,
    SezLut,
}

impl SupplyKind {
    pub fn parse(s: &str) -> Option<SupplyKind> {
        [
            SupplyKind::Regular,
            SupplyKind::ExportWithTax,
            SupplyKind::ExportLut,
            SupplyKind::SezWithTax,
            SupplyKind::SezLut,
        ]
        .into_iter()
        .find(|k| k.as_str() == s)
    }
    pub fn as_str(self) -> &'static str {
        match self {
            SupplyKind::Regular => "Regular",
            SupplyKind::ExportWithTax => "ExportWithTax",
            SupplyKind::ExportLut => "ExportLut",
            SupplyKind::SezWithTax => "SezWithTax",
            SupplyKind::SezLut => "SezLut",
        }
    }
    pub fn zero_rated(self) -> bool {
        self != SupplyKind::Regular
    }
    /// Zero-rated supplies are always inter-state (IGST).
    pub fn forces_igst(self) -> bool {
        self.zero_rated()
    }
    /// Under LUT/bond no tax is charged at all.
    pub fn charges_tax(self) -> bool {
        !matches!(self, SupplyKind::ExportLut | SupplyKind::SezLut)
    }
    pub fn is_export(self) -> bool {
        matches!(self, SupplyKind::ExportWithTax | SupplyKind::ExportLut)
    }
}

/// Invoice value above which an inter-state B2C invoice is reported invoice-wise (B2CL).
/// Notification 12/2024-CT lowered it from Rs 2.5 lakh to Rs 1 lakh w.e.f. 1 Aug 2024.
/// (GSTN's portal adopted the change later; check the portal advisory for the period filed.)
pub fn b2cl_threshold(invoice_date: &str) -> Paise {
    if invoice_date >= "2024-08-01" {
        10_000_000 // Rs 1,00,000.00 in paise
    } else {
        25_000_000 // Rs 2,50,000.00 in paise
    }
}

/// How input tax credit settles output tax, per Section 49 / Rule 88A of the CGST Act:
/// IGST credit first against IGST, then CGST/SGST; CGST credit against CGST then IGST;
/// SGST credit against SGST then IGST; CGST and SGST never cross; cess only against cess.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Utilisation {
    pub from_igst: TaxSplit,
    pub from_cgst: TaxSplit,
    pub from_sgst: TaxSplit,
    pub from_cess: TaxSplit,
    /// Liability left to pay in cash.
    pub cash: TaxSplit,
    /// Credit carried forward.
    pub carry_forward: TaxSplit,
}

pub fn utilise_itc(liability: TaxSplit, credit: TaxSplit) -> Utilisation {
    let mut l = liability;
    let mut c = credit;
    let mut u = Utilisation::default();
    fn take(credit: &mut Paise, due: &mut Paise, used: &mut Paise) {
        let x = (*credit).min(*due).max(0);
        *credit -= x;
        *due -= x;
        *used += x;
    }
    take(&mut c.igst, &mut l.igst, &mut u.from_igst.igst);
    // Remaining IGST credit goes first to the head whose own credit falls shorter,
    // which minimises cash outgo.
    let short_c = (l.cgst - c.cgst).max(0);
    let short_s = (l.sgst - c.sgst).max(0);
    if short_c >= short_s {
        let mut cap = short_c;
        take(&mut c.igst, &mut cap, &mut u.from_igst.cgst);
        l.cgst -= u.from_igst.cgst;
        let mut cap = short_s;
        take(&mut c.igst, &mut cap, &mut u.from_igst.sgst);
        l.sgst -= u.from_igst.sgst;
    } else {
        let mut cap = short_s;
        take(&mut c.igst, &mut cap, &mut u.from_igst.sgst);
        l.sgst -= u.from_igst.sgst;
        let mut cap = short_c;
        take(&mut c.igst, &mut cap, &mut u.from_igst.cgst);
        l.cgst -= u.from_igst.cgst;
    }
    take(&mut c.cgst, &mut l.cgst, &mut u.from_cgst.cgst);
    take(&mut c.cgst, &mut l.igst, &mut u.from_cgst.igst);
    take(&mut c.sgst, &mut l.sgst, &mut u.from_sgst.sgst);
    take(&mut c.sgst, &mut l.igst, &mut u.from_sgst.igst);
    take(&mut c.cess, &mut l.cess, &mut u.from_cess.cess);
    u.cash = l;
    u.carry_forward = c;
    u
}

/// HSN/SAC codes are 2 to 8 digits.
pub fn validate_hsn(hsn: &str) -> Result<(), String> {
    let h = hsn.trim();
    if h.is_empty() || ((2..=8).contains(&h.len()) && h.bytes().all(|b| b.is_ascii_digit())) {
        Ok(())
    } else {
        Err(format!("HSN/SAC '{h}' must be 2 to 8 digits"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(igst: Paise, cgst: Paise, sgst: Paise, cess: Paise) -> TaxSplit {
        TaxSplit {
            cgst,
            sgst,
            igst,
            cess,
        }
    }

    #[test]
    fn itc_utilisation_follows_statutory_order() {
        // IGST credit 120 pays IGST 100, then 20 to the CGST shortfall; SGST credit pays SGST.
        let u = utilise_itc(ts(100, 50, 50, 0), ts(120, 0, 30, 0));
        assert_eq!(u.from_igst, ts(100, 20, 0, 0));
        assert_eq!(u.from_sgst.sgst, 30);
        assert_eq!(u.cash, ts(0, 30, 20, 0));
        assert_eq!(u.carry_forward, TaxSplit::default());
        // CGST credit never pays SGST; excess CGST credit pays IGST.
        let u = utilise_itc(ts(40, 0, 50, 5), ts(0, 100, 0, 0));
        assert_eq!(u.from_cgst, ts(40, 0, 0, 0));
        assert_eq!(u.cash, ts(0, 0, 50, 5));
        assert_eq!(u.carry_forward.cgst, 60);
    }

    #[test]
    fn b2cl_threshold_is_date_effective() {
        assert_eq!(b2cl_threshold("2024-07-31"), 25_000_000);
        assert_eq!(b2cl_threshold("2024-08-01"), 10_000_000);
    }

    #[test]
    fn supply_kinds_and_hsn() {
        assert!(SupplyKind::ExportLut.zero_rated() && !SupplyKind::ExportLut.charges_tax());
        assert!(SupplyKind::SezWithTax.forces_igst() && SupplyKind::SezWithTax.charges_tax());
        assert!(!SupplyKind::Regular.zero_rated());
        assert!(validate_hsn("8471").is_ok() && validate_hsn("").is_ok());
        assert!(validate_hsn("1").is_err() && validate_hsn("84A1").is_err());
    }

    #[test]
    fn intra_state_splits_cgst_sgst() {
        let t = compute(100_000, 1800, 0, true); // 1000.00 @18%
        assert_eq!(
            t,
            TaxSplit {
                cgst: 9_000,
                sgst: 9_000,
                igst: 0,
                cess: 0
            }
        );
    }

    #[test]
    fn inter_state_is_igst_with_cess() {
        let t = compute(100_000, 2800, 1200, false);
        assert_eq!(t.igst, 28_000);
        assert_eq!(t.cess, 12_000);
        assert_eq!(t.total(), 40_000);
    }

    #[test]
    fn half_rounding_per_component() {
        // 10.05 @ 5% = 0.5025 -> each half 0.25125 -> 0.25
        let t = compute(1_005, 500, 0, true);
        assert_eq!((t.cgst, t.sgst), (25, 25));
        // 0.03 @ 5% inter = 0.0015 -> 0.00 ; 0.10 @ 5% = 0.005 -> 0.01 (half away from zero)
        assert_eq!(compute(10, 500, 0, false).igst, 1);
    }

    #[test]
    fn inclusive_back_calculation() {
        assert_eq!(taxable_from_inclusive(118_000, 1800, 0), 100_000);
    }

    #[test]
    fn gstin_checksum() {
        assert!(validate_gstin("27AAPFU0939F1ZV").is_ok());
        assert!(validate_gstin("27AAPFU0939F1ZX").is_err());
        assert!(validate_gstin("99AAPFU0939F1ZV").is_err());
        assert!(validate_gstin("27AAPF").is_err());
    }
}
