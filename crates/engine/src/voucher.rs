//! Voucher types, double-entry validation and GST invoice line construction.
use crate::gst::{self, TaxSplit};
use crate::money::Paise;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BaseType {
    Contra,
    Payment,
    Receipt,
    Journal,
    Sales,
    Purchase,
    CreditNote,
    DebitNote,
    Memorandum,
    /// Inventory only: transfers between godowns, consumption/production, adjustments.
    StockJournal,
}

impl BaseType {
    pub const ALL: [BaseType; 10] = [
        BaseType::Contra,
        BaseType::Payment,
        BaseType::Receipt,
        BaseType::Journal,
        BaseType::Sales,
        BaseType::Purchase,
        BaseType::CreditNote,
        BaseType::DebitNote,
        BaseType::Memorandum,
        BaseType::StockJournal,
    ];

    pub fn name(self) -> &'static str {
        match self {
            BaseType::Contra => "Contra",
            BaseType::Payment => "Payment",
            BaseType::Receipt => "Receipt",
            BaseType::Journal => "Journal",
            BaseType::Sales => "Sales",
            BaseType::Purchase => "Purchase",
            BaseType::CreditNote => "Credit Note",
            BaseType::DebitNote => "Debit Note",
            BaseType::Memorandum => "Memorandum",
            BaseType::StockJournal => "Stock Journal",
        }
    }

    pub fn from_name(s: &str) -> Option<BaseType> {
        Self::ALL
            .into_iter()
            .find(|b| b.name().eq_ignore_ascii_case(s.trim()))
    }

    /// Memorandum vouchers are recorded but never affect the books.
    pub fn affects_books(self) -> bool {
        self != BaseType::Memorandum
    }

    /// +1 when the party is debited (outward: sales, debit note), -1 when credited.
    pub fn invoice_party_sign(self) -> Option<i64> {
        match self {
            BaseType::Sales | BaseType::DebitNote => Some(1),
            BaseType::Purchase | BaseType::CreditNote => Some(-1),
            _ => None,
        }
    }
}

/// One journal line. `amount` > 0 is Debit, < 0 is Credit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub ledger_id: i64,
    pub amount: Paise,
}

/// Every posted voucher must balance: sum of debits equals sum of credits.
pub fn validate_balanced(lines: &[Line]) -> Result<(), String> {
    if lines.len() < 2 {
        return Err("A voucher needs at least two ledger entries".into());
    }
    if lines.iter().any(|l| l.amount == 0) {
        return Err("Ledger entries cannot have a zero amount".into());
    }
    if !lines.iter().any(|l| l.amount > 0) || !lines.iter().any(|l| l.amount < 0) {
        return Err("A voucher needs at least one debit and one credit".into());
    }
    let diff: i128 = lines.iter().map(|l| l.amount as i128).sum();
    if diff != 0 {
        return Err(format!(
            "Debit and credit totals differ by {}",
            crate::money::format_plain(diff as i64)
        ));
    }
    Ok(())
}

/// Voucher-type specific rules (cash/bank participation).
pub fn validate_type_rules(
    base: BaseType,
    lines: &[Line],
    is_cash_or_bank: impl Fn(i64) -> bool,
) -> Result<(), String> {
    match base {
        BaseType::Contra if !lines.iter().all(|l| is_cash_or_bank(l.ledger_id)) => {
            Err("Contra vouchers can only use cash and bank ledgers".into())
        }
        BaseType::Payment
            if !lines
                .iter()
                .any(|l| l.amount < 0 && is_cash_or_bank(l.ledger_id)) =>
        {
            Err("A payment must credit a cash or bank ledger".into())
        }
        BaseType::Receipt
            if !lines
                .iter()
                .any(|l| l.amount > 0 && is_cash_or_bank(l.ledger_id)) =>
        {
            Err("A receipt must debit a cash or bank ledger".into())
        }
        _ => Ok(()),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvoiceItem {
    /// Sales / purchase (or return) ledger.
    pub ledger_id: i64,
    pub taxable: Paise,
    pub rate_bp: u32,
    pub cess_bp: u32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct DutyLedgers {
    pub cgst: Option<i64>,
    pub sgst: Option<i64>,
    pub igst: Option<i64>,
    pub cess: Option<i64>,
}

/// Build balanced journal lines for a GST invoice-style voucher.
/// Returns the lines plus the computed tax per item (for GST registers).
pub fn invoice_lines(
    base: BaseType,
    party_ledger_id: i64,
    items: &[InvoiceItem],
    intra_state: bool,
    duties: DutyLedgers,
) -> Result<(Vec<Line>, Vec<TaxSplit>), String> {
    invoice_lines_with(
        base,
        party_ledger_id,
        items,
        intra_state,
        duties,
        TaxMode::Charge,
    )
}

/// How tax on an invoice is treated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaxMode {
    /// Normal: tax is computed and posted to the duty ledgers.
    Charge,
    /// Reverse charge: tax is computed for the GST registers but not charged on the invoice;
    /// the recipient's liability and its input credit offset in the same duty ledgers.
    ReverseCharge,
    /// Zero-rated under LUT/bond: no tax at all.
    None,
}

pub fn invoice_lines_with(
    base: BaseType,
    party_ledger_id: i64,
    items: &[InvoiceItem],
    intra_state: bool,
    duties: DutyLedgers,
    mode: TaxMode,
) -> Result<(Vec<Line>, Vec<TaxSplit>), String> {
    let sign = base
        .invoice_party_sign()
        .ok_or_else(|| format!("{} vouchers are not invoices", base.name()))?;
    if items.is_empty() {
        return Err("An invoice needs at least one item line".into());
    }
    let mut lines = Vec::new();
    let mut taxes = Vec::new();
    let mut totals = TaxSplit::default();
    for it in items {
        if it.taxable <= 0 {
            return Err("Taxable value must be positive".into());
        }
        let t = if mode == TaxMode::None {
            TaxSplit::default()
        } else {
            gst::compute(it.taxable, it.rate_bp, it.cess_bp, intra_state)
        };
        lines.push(Line {
            ledger_id: it.ledger_id,
            amount: -sign * it.taxable,
        });
        totals.cgst += t.cgst;
        totals.sgst += t.sgst;
        totals.igst += t.igst;
        totals.cess += t.cess;
        taxes.push(t);
    }
    for (amt, ledger, label) in [
        (totals.cgst, duties.cgst, "CGST"),
        (totals.sgst, duties.sgst, "SGST/UTGST"),
        (totals.igst, duties.igst, "IGST"),
        (totals.cess, duties.cess, "Cess"),
    ] {
        if amt != 0 && mode == TaxMode::Charge {
            let id = ledger.ok_or_else(|| {
                format!("No {label} ledger found under Duties & Taxes. Create one with tax type {label}.")
            })?;
            lines.push(Line {
                ledger_id: id,
                amount: -sign * amt,
            });
        }
    }
    let party_total: Paise = -lines.iter().map(|l| l.amount).sum::<Paise>();
    lines.insert(
        0,
        Line {
            ledger_id: party_ledger_id,
            amount: party_total,
        },
    );
    validate_balanced(&lines)?;
    Ok((lines, taxes))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DUTIES: DutyLedgers = DutyLedgers {
        cgst: Some(10),
        sgst: Some(11),
        igst: Some(12),
        cess: Some(13),
    };

    #[test]
    fn balanced_and_unbalanced() {
        assert!(validate_balanced(&[
            Line {
                ledger_id: 1,
                amount: 500
            },
            Line {
                ledger_id: 2,
                amount: -500
            }
        ])
        .is_ok());
        assert!(validate_balanced(&[
            Line {
                ledger_id: 1,
                amount: 500
            },
            Line {
                ledger_id: 2,
                amount: -499
            }
        ])
        .is_err());
        assert!(validate_balanced(&[
            Line {
                ledger_id: 1,
                amount: 0
            },
            Line {
                ledger_id: 2,
                amount: 0
            }
        ])
        .is_err());
        assert!(validate_balanced(&[Line {
            ledger_id: 1,
            amount: 5
        }])
        .is_err());
    }

    #[test]
    fn payment_must_credit_cash_or_bank() {
        let cash = |id: i64| id == 1;
        let ok = [
            Line {
                ledger_id: 2,
                amount: 100,
            },
            Line {
                ledger_id: 1,
                amount: -100,
            },
        ];
        let bad = [
            Line {
                ledger_id: 1,
                amount: 100,
            },
            Line {
                ledger_id: 2,
                amount: -100,
            },
        ];
        assert!(validate_type_rules(BaseType::Payment, &ok, cash).is_ok());
        assert!(validate_type_rules(BaseType::Payment, &bad, cash).is_err());
        assert!(validate_type_rules(BaseType::Receipt, &bad, cash).is_ok());
        assert!(validate_type_rules(BaseType::Contra, &ok, cash).is_err());
    }

    #[test]
    fn intra_state_sale_with_two_rates() {
        let items = [
            InvoiceItem {
                ledger_id: 5,
                taxable: 100_000,
                rate_bp: 1800,
                cess_bp: 0,
            },
            InvoiceItem {
                ledger_id: 5,
                taxable: 50_000,
                rate_bp: 500,
                cess_bp: 0,
            },
        ];
        let (lines, taxes) = invoice_lines(BaseType::Sales, 1, &items, true, DUTIES).unwrap();
        // party Dr 1500 + 180 + 25 = 1705.00
        assert_eq!(
            lines[0],
            Line {
                ledger_id: 1,
                amount: 170_500
            }
        );
        assert_eq!(taxes[1].cgst, 1_250);
        assert!(lines.contains(&Line {
            ledger_id: 10,
            amount: -10_250
        }));
        assert!(lines.contains(&Line {
            ledger_id: 11,
            amount: -10_250
        }));
        assert!(!lines.iter().any(|l| l.ledger_id == 12));
    }

    #[test]
    fn inter_state_purchase_debits_input_igst() {
        let items = [InvoiceItem {
            ledger_id: 6,
            taxable: 200_000,
            rate_bp: 1200,
            cess_bp: 0,
        }];
        let (lines, _) = invoice_lines(BaseType::Purchase, 2, &items, false, DUTIES).unwrap();
        assert_eq!(
            lines[0],
            Line {
                ledger_id: 2,
                amount: -224_000
            }
        );
        assert!(lines.contains(&Line {
            ledger_id: 12,
            amount: 24_000
        }));
    }

    #[test]
    fn credit_note_reverses_sale() {
        let items = [InvoiceItem {
            ledger_id: 5,
            taxable: 10_000,
            rate_bp: 1800,
            cess_bp: 0,
        }];
        let (lines, _) = invoice_lines(BaseType::CreditNote, 1, &items, true, DUTIES).unwrap();
        assert_eq!(lines[0].amount, -11_800);
        assert!(lines.contains(&Line {
            ledger_id: 5,
            amount: 10_000
        }));
    }

    #[test]
    fn reverse_charge_and_lut_post_no_tax() {
        let items = [InvoiceItem {
            ledger_id: 6,
            taxable: 100_000,
            rate_bp: 1800,
            cess_bp: 0,
        }];
        let (lines, taxes) = invoice_lines_with(
            BaseType::Purchase,
            2,
            &items,
            true,
            DutyLedgers::default(),
            TaxMode::ReverseCharge,
        )
        .unwrap();
        assert_eq!(
            lines,
            vec![
                Line {
                    ledger_id: 2,
                    amount: -100_000
                },
                Line {
                    ledger_id: 6,
                    amount: 100_000
                }
            ]
        );
        assert_eq!(
            (taxes[0].cgst, taxes[0].sgst),
            (9_000, 9_000),
            "tax still computed for registers"
        );
        let (lines, taxes) = invoice_lines_with(
            BaseType::Sales,
            1,
            &items,
            false,
            DutyLedgers::default(),
            TaxMode::None,
        )
        .unwrap();
        assert_eq!(lines[0].amount, 100_000);
        assert_eq!(taxes[0], TaxSplit::default());
    }

    #[test]
    fn missing_duty_ledger_is_an_error() {
        let items = [InvoiceItem {
            ledger_id: 5,
            taxable: 10_000,
            rate_bp: 1800,
            cess_bp: 0,
        }];
        assert!(invoice_lines(BaseType::Sales, 1, &items, false, DutyLedgers::default()).is_err());
        assert!(invoice_lines(BaseType::Journal, 1, &items, false, DUTIES).is_err());
    }
}
