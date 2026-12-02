mod common;
use common::*;

#[tokio::test]
async fn invoice_document_matches_books() {
    let (_d, c) = setup().await;
    let party = ledger_with(
        &c,
        "Acme Ltd",
        "Sundry Debtors",
        serde_json::json!({"gstin":"27AAPFU0939F1ZV","state_code":"27"}),
    )
    .await;
    let sales = ledger_with(&c, "Sales 18", "Sales Accounts", serde_json::json!({})).await;
    let id = invoice(&c, "Sales", "2024-04-10", party, sales, 100_000, 1800).await;
    let d = c.invoice_document(id).await.unwrap();
    assert_eq!(
        (d.taxable, d.tax, d.total, d.other),
        (100_000, 18_000, 118_000, 0)
    );
    assert_eq!(d.title, "TAX INVOICE");
    assert_eq!(d.words, "Rupees One Thousand One Hundred Eighty Only");
    assert_eq!(d.slabs.len(), 1);
    assert_eq!(d.slabs[0].cgst + d.slabs[0].sgst, 18_000);
    assert_eq!(d.party.unwrap().name, "Acme Ltd");
    // plain vouchers are not invoices
    let cash = cash(&c).await;
    let j = c
        .save_voucher(plain(
            vtype(&c, "Receipt").await,
            "2024-04-11",
            &[(cash, 100), (party, -100)],
        ))
        .await
        .unwrap();
    assert!(c.invoice_document(j).await.is_err());
    // settings validation
    let mut s = c.print_settings().await.unwrap();
    assert_eq!(s.invoice_template, "A4");
    s.logo = "javascript:alert(1)".into();
    assert!(c.save_print_settings(s.clone()).await.is_err());
    s.logo = String::new();
    s.invoice_template = "Thermal".into();
    c.save_print_settings(s).await.unwrap();
}

#[tokio::test]
async fn interstate_cancelled_and_credit_note() {
    let (_d, c) = setup().await;
    let party = ledger_with(
        &c,
        "Far Co",
        "Sundry Debtors",
        serde_json::json!({"gstin":"29AAPFU0939F1ZR","state_code":"29"}),
    )
    .await;
    let walkin = ledger_with(&c, "Walk-in", "Sundry Debtors", serde_json::json!({})).await;
    let walkin2 = ledger_with(&c, "Walk-in 2", "Sundry Debtors", serde_json::json!({})).await;
    let sales = ledger_with(&c, "Sales 5", "Sales Accounts", serde_json::json!({})).await;
    let id = invoice(&c, "Sales", "2024-04-10", party, sales, 200_000, 500).await;
    let d = c.invoice_document(id).await.unwrap();
    assert_eq!(
        (d.slabs[0].igst, d.slabs[0].cgst, d.total),
        (10_000, 0, 210_000)
    );
    let cn = invoice(&c, "Credit Note", "2024-04-12", walkin, sales, 100_000, 500).await;
    assert_eq!(c.invoice_document(cn).await.unwrap().title, "CREDIT NOTE");
    // unregistered buyer: plain INVOICE, not TAX INVOICE
    let w = invoice(&c, "Sales", "2024-04-13", walkin2, sales, 100, 0).await;
    assert_eq!(c.invoice_document(w).await.unwrap().title, "INVOICE");
    c.cancel_voucher(id, "dup").await.unwrap();
    assert!(c.invoice_document(id).await.unwrap().cancelled);
}

#[tokio::test]
async fn accounting_voucher_prints_debits_credits_and_words_but_invoices_do_not() {
    let (_d, c) = setup().await;
    let cash = cash(&c).await;
    let rent = ledger_with(&c, "Rent", "Indirect Expenses", serde_json::json!({})).await;
    let v = c
        .save_voucher(plain(
            vtype(&c, "Payment").await,
            "2024-06-01",
            &[(rent, 123_456), (cash, -123_456)],
        ))
        .await
        .unwrap();
    let d = c.voucher_document(v).await.unwrap();
    assert_eq!(d.title, "PAYMENT VOUCHER");
    assert_eq!(d.total, 123_456);
    assert_eq!(
        d.lines
            .iter()
            .map(|l| (l.ledger.as_str(), l.debit, l.credit))
            .collect::<Vec<_>>(),
        vec![("Rent", 123_456, 0), ("Cash", 0, 123_456)]
    );
    assert!(d.words.contains("Only"));
    assert!(c.voucher_document(9999).await.is_err());
}
