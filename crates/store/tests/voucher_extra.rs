mod common;
use common::*;
use techomato_store::{BankDetail, VoucherExtra};

#[tokio::test]
async fn bank_allocation_round_trips_and_optional_stays_out_of_books() {
    let (_d, c) = setup().await;
    let cash = cash(&c).await;
    let rent = ledger_with(&c, "Rent", "Indirect Expenses", serde_json::json!({})).await;
    let pay = vtype(&c, "Payment").await;

    let mut v = plain(pay, "2024-07-01", &[(rent, 500), (cash, -500)]);
    v.extra = VoucherExtra { bank: Some(BankDetail { txn_type: "Cheque".into(), inst_no: "000123".into(), inst_date: Some("2024-07-01".into()), bank_name: "HDFC".into() }), ..Default::default() };
    let id = c.save_voucher(v).await.unwrap();
    let got = c.voucher(id).await.unwrap().extra.bank.unwrap();
    assert_eq!((got.txn_type.as_str(), got.inst_no.as_str(), got.bank_name.as_str()), ("Cheque", "000123", "HDFC"));

    let mut bad = plain(pay, "2024-07-02", &[(rent, 1), (cash, -1)]);
    bad.extra.bank = Some(BankDetail { txn_type: "Carrier pigeon".into(), inst_no: String::new(), inst_date: None, bank_name: String::new() });
    assert!(c.save_voucher(bad).await.is_err(), "unknown transaction type");
    let mut bad = plain(pay, "2024-07-02", &[(rent, 1), (cash, -1)]);
    bad.extra.post_dated = true;
    assert!(c.save_voucher(bad).await.is_err(), "post-dated needs an instrument date");

    let before = c.trial_balance("2024-04-01", "2025-03-31", None).await.unwrap();
    let mut opt = plain(pay, "2024-07-03", &[(rent, 9000), (cash, -9000)]);
    opt.extra.optional = true;
    let oid = c.save_voucher(opt).await.unwrap();
    assert!(c.voucher(oid).await.unwrap().extra.optional);
    let after = c.trial_balance("2024-04-01", "2025-03-31", None).await.unwrap();
    assert_eq!(before.iter().map(|r| r.bal.closing).collect::<Vec<_>>(), after.iter().map(|r| r.bal.closing).collect::<Vec<_>>(), "optional voucher must not move the books");
}

#[tokio::test]
async fn instrument_reports_list_post_dated_and_deposits() {
    let (_d, c) = setup().await;
    let cash = cash(&c).await;
    let rent = ledger_with(&c, "Rent", "Indirect Expenses", serde_json::json!({})).await;
    let pay = vtype(&c, "Payment").await;
    let mut v = plain(pay, "2024-07-01", &[(rent, 500), (cash, -500)]);
    v.extra = VoucherExtra { post_dated: true, bank: Some(BankDetail { txn_type: "Cheque".into(), inst_no: "9".into(), inst_date: Some("2024-08-01".into()), bank_name: String::new() }), ..Default::default() };
    c.save_voucher(v).await.unwrap();
    let r = c.bank_instruments("post-dated", "2024-04-01", "2025-03-31").await.unwrap();
    assert_eq!((r.len(), r[0].inst_no.as_str(), r[0].amount), (1, "9", 500));
    assert_eq!(c.bank_instruments("payment", "2024-04-01", "2025-03-31").await.unwrap().len(), 1);
    assert!(c.bank_instruments("deposit", "2024-04-01", "2025-03-31").await.unwrap().is_empty());
    assert!(c.bank_instruments("bogus", "2024-04-01", "2025-03-31").await.is_err());
}

#[tokio::test]
async fn dispatch_details_only_on_invoice_types() {
    let (_d, c) = setup().await;
    let cash = cash(&c).await;
    let rent = ledger_with(&c, "Rent", "Indirect Expenses", serde_json::json!({})).await;
    let pay = vtype(&c, "Payment").await;
    let mut v = plain(pay, "2024-07-01", &[(rent, 5), (cash, -5)]);
    v.extra.dispatch = Some(techomato_store::Dispatch { vehicle_no: "MH12AB1234".into(), ..Default::default() });
    assert!(c.save_voucher(v).await.is_err(), "a payment has no dispatch details");
}
