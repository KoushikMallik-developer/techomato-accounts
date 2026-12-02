//! Printable documents. The store assembles every figure from the books (nothing is
//! re-computed in the UI); templates only lay it out.
use crate::{invalid, Company, Perm, Result};
use serde::{Deserialize, Serialize};
use techomato_engine::words::amount_in_words;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct PrintSettings {
    pub logo: String,
    pub invoice_terms: String,
    pub bank_details: String,
    pub invoice_footer: String,
    pub invoice_template: String,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct DocParty {
    pub name: String,
    pub address: String,
    pub gstin: String,
    pub state_code: String,
}

#[derive(Debug, Serialize)]
pub struct DocLine {
    pub description: String,
    pub hsn: String,
    /// Thousandths; 0 for non-item (ledger) lines.
    pub qty: i64,
    pub unit: String,
    pub rate: i64,
    pub amount: i64,
    pub gst_rate_bp: i64,
}

#[derive(Debug, Serialize, Default, Clone)]
pub struct TaxSlab {
    pub rate_bp: i64,
    pub taxable: i64,
    pub cgst: i64,
    pub sgst: i64,
    pub igst: i64,
    pub cess: i64,
}

#[derive(Debug, Serialize)]
pub struct InvoiceDoc {
    pub title: String,
    pub company_name: String,
    pub company_address: String,
    pub company_gstin: String,
    pub company_state: String,
    pub company_phone: String,
    pub company_email: String,
    pub settings: PrintSettings,
    pub number: String,
    pub date: String,
    pub reference: String,
    pub narration: String,
    pub party: Option<DocParty>,
    pub place_of_supply: String,
    pub reverse_charge: bool,
    pub cancelled: bool,
    pub lines: Vec<DocLine>,
    pub slabs: Vec<TaxSlab>,
    pub taxable: i64,
    pub tax: i64,
    /// Total less taxable and tax: rounding or other charges booked on the invoice.
    pub other: i64,
    pub total: i64,
    pub words: String,
    pub dispatch: Option<crate::vouchers::Dispatch>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VoucherDocLine {
    pub ledger: String,
    pub debit: i64,
    pub credit: i64,
}

/// A printable accounting voucher (receipt, payment, journal, contra...).
#[derive(Debug, Clone, Serialize)]
pub struct VoucherDoc {
    pub title: String,
    pub company_name: String,
    pub company_address: String,
    pub company_gstin: String,
    pub settings: PrintSettings,
    pub number: String,
    pub date: String,
    pub reference: String,
    pub narration: String,
    pub cancelled: bool,
    pub lines: Vec<VoucherDocLine>,
    pub total: i64,
    pub words: String,
}

impl Company {
    pub async fn print_settings(&self) -> Result<PrintSettings> {
        self.require_login()?;
        Ok(sqlx::query_as("SELECT logo,invoice_terms,bank_details,invoice_footer,invoice_template FROM company WHERE id=1")
            .fetch_one(&self.pool).await?)
    }

    pub async fn save_print_settings(&self, s: PrintSettings) -> Result<()> {
        self.require(Perm::ManageCompany)?;
        if !["A4", "A5", "Thermal"].contains(&s.invoice_template.as_str()) {
            return invalid("Unknown invoice template");
        }
        if !s.logo.is_empty()
            && !(s.logo.starts_with("data:image/png;base64,")
                || s.logo.starts_with("data:image/jpeg;base64,"))
        {
            return invalid("Logo must be a PNG or JPEG image");
        }
        if s.logo.len() > 400_000 {
            return invalid("Logo is too large; use an image under about 300 KB");
        }
        sqlx::query("UPDATE company SET logo=?,invoice_terms=?,bank_details=?,invoice_footer=?,invoice_template=? WHERE id=1")
            .bind(&s.logo).bind(&s.invoice_terms).bind(&s.bank_details).bind(&s.invoice_footer).bind(&s.invoice_template)
            .execute(&self.pool).await?;
        self.audit("save", "print settings", None, &s.invoice_template)
            .await
    }

    /// Everything needed to print an accounting voucher. Invoices and stock journals have their own layouts.
    pub async fn voucher_document(&self, voucher_id: i64) -> Result<VoucherDoc> {
        self.require_any(&[Perm::Reports, Perm::VoucherCreate])?;
        let v = self.voucher(voucher_id).await?;
        if v.is_invoice || v.lines.is_empty() {
            return invalid(
                "Only accounting vouchers can be printed this way; invoices have their own print",
            );
        }
        let info = self.info().await?;
        let mut lines = vec![];
        for l in &v.lines {
            let ledger: String = sqlx::query_scalar("SELECT name FROM ledgers WHERE id=?")
                .bind(l.ledger_id)
                .fetch_one(&self.pool)
                .await?;
            lines.push(VoucherDocLine {
                ledger,
                debit: l.amount.max(0),
                credit: (-l.amount).max(0),
            });
        }
        let total: i64 = lines.iter().map(|l| l.debit).sum();
        Ok(VoucherDoc {
            title: format!("{} VOUCHER", v.voucher_type.to_uppercase()),
            company_name: info.name,
            company_address: info.address,
            company_gstin: info.gstin,
            settings: self.print_settings().await?,
            number: v.number,
            date: v.date,
            reference: v.reference,
            narration: v.narration,
            cancelled: v.cancelled,
            lines,
            total,
            words: amount_in_words(total),
        })
    }

    /// Everything needed to print an invoice voucher (sales, purchase, credit/debit note).
    pub async fn invoice_document(&self, voucher_id: i64) -> Result<InvoiceDoc> {
        self.require_any(&[Perm::Reports, Perm::VoucherCreate])?;
        let v = self.voucher(voucher_id).await?;
        if !v.is_invoice {
            return invalid("Only invoice vouchers can be printed as invoices");
        }
        let info = self.info().await?;
        let settings = self.print_settings().await?;
        let party: Option<DocParty> = match v.party_ledger_id {
            Some(id) => {
                sqlx::query_as("SELECT name,address,gstin,state_code FROM ledgers WHERE id=?")
                    .bind(id)
                    .fetch_optional(&self.pool)
                    .await?
            }
            None => None,
        };
        let total: i64 = match v.party_ledger_id {
            Some(p) => v
                .lines
                .iter()
                .filter(|l| l.ledger_id == p)
                .map(|l| l.amount)
                .sum::<i64>()
                .abs(),
            None => 0,
        };
        // Item lines when the invoice carries stock, otherwise one line per ledger.
        let mut lines: Vec<DocLine> = sqlx::query_as::<_, (String, String, i64, String, i64, i64, i64)>(
            "SELECT i.name, i.hsn, il.qty, u.symbol, il.rate, il.amount,
               COALESCE((SELECT g.rate_bp FROM gst_lines g WHERE g.voucher_id=il.voucher_id AND g.item_id=il.item_id LIMIT 1), i.gst_rate_bp)
             FROM inventory_lines il JOIN stock_items i ON i.id=il.item_id JOIN units u ON u.id=i.unit_id
             WHERE il.voucher_id=? ORDER BY il.line_no",
        ).bind(voucher_id).fetch_all(&self.pool).await?
        .into_iter().map(|(description, hsn, qty, unit, rate, amount, gst_rate_bp)| DocLine { description, hsn, qty: qty.abs(), unit, rate, amount, gst_rate_bp }).collect();
        if lines.is_empty() {
            for g in &v.gst {
                let name: String = sqlx::query_scalar("SELECT name FROM ledgers WHERE id=?")
                    .bind(g.ledger_id)
                    .fetch_one(&self.pool)
                    .await?;
                lines.push(DocLine {
                    description: name,
                    hsn: String::new(),
                    qty: 0,
                    unit: String::new(),
                    rate: 0,
                    amount: g.taxable,
                    gst_rate_bp: g.rate_bp,
                });
            }
        }
        let mut slabs: Vec<TaxSlab> = vec![];
        for g in &v.gst {
            let i = match slabs.iter().position(|s| s.rate_bp == g.rate_bp) {
                Some(i) => i,
                None => {
                    slabs.push(TaxSlab {
                        rate_bp: g.rate_bp,
                        ..Default::default()
                    });
                    slabs.len() - 1
                }
            };
            let s = &mut slabs[i];
            (s.taxable, s.cgst, s.sgst, s.igst, s.cess) = (
                s.taxable + g.taxable,
                s.cgst + g.cgst,
                s.sgst + g.sgst,
                s.igst + g.igst,
                s.cess + g.cess,
            );
        }
        slabs.sort_by_key(|s| s.rate_bp);
        let taxable: i64 = slabs.iter().map(|s| s.taxable).sum();
        let tax: i64 = slabs
            .iter()
            .map(|s| s.cgst + s.sgst + s.igst + s.cess)
            .sum();
        let title = match v.base_type.as_str() {
            "Sales" if party.as_ref().is_some_and(|p| !p.gstin.is_empty()) => "TAX INVOICE",
            "Sales" => "INVOICE",
            "Purchase" => "PURCHASE INVOICE",
            "Credit Note" => "CREDIT NOTE",
            "Debit Note" => "DEBIT NOTE",
            _ => "INVOICE",
        }
        .to_string();
        Ok(InvoiceDoc {
            title,
            company_name: info.name,
            company_address: info.address,
            company_gstin: info.gstin,
            company_state: info.state_code,
            company_phone: info.phone,
            company_email: info.email,
            settings,
            number: v.number,
            date: v.date,
            reference: v.reference,
            narration: v.narration,
            party,
            place_of_supply: v.place_of_supply,
            reverse_charge: v.reverse_charge,
            cancelled: v.cancelled,
            lines,
            slabs,
            taxable,
            tax,
            other: total - taxable - tax,
            total,
            words: amount_in_words(total),
            dispatch: v.extra.dispatch,
        })
    }
}
