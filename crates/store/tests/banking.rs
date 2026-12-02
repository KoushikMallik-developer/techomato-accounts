mod common;
use common::*;
use techomato_store::*;

#[tokio::test]
async fn reconciliation_and_lock() {
    let (_d, c) = setup().await;
    let bank = ledger_with(&c, "HDFC", "Bank Accounts", serde_json::json!({})).await;
    let cash = cash(&c).await;
    let rec = vtype(&c, "Receipt").await;
    let pay = vtype(&c, "Payment").await;
    let r = c
        .save_voucher(plain(
            rec,
            "2024-04-02",
            &[(bank, 500_000), (cash, -500_000)],
        ))
        .await
        .unwrap();
    let p = c
        .save_voucher(plain(
            pay,
            "2024-04-05",
            &[(bank, -120_000), (cash, 120_000)],
        ))
        .await
        .unwrap();
    assert_eq!(c.bank_ledgers().await.unwrap().len(), 1);

    let b = c.bank_book(bank, FROM, TO).await.unwrap();
    assert_eq!(
        (
            b.balance_books,
            b.balance_bank,
            b.uncleared_deposits,
            b.uncleared_payments
        ),
        (380_000, 0, 500_000, 120_000)
    );

    let st = parse_statement("Date,Narration,Debit,Credit\n03/04/2024,DEP,,5000\n09/04/2024,CHQ,1200,\n20/04/2024,FEE,10,\n").unwrap();
    let m = c.match_statement(bank, st, 5).await.unwrap();
    assert_eq!(
        (m[0].voucher_id, m[1].voucher_id, m[2].voucher_id),
        (Some(r), Some(p), None)
    );

    c.set_bank_date(r, bank, Some("2024-04-03".into()))
        .await
        .unwrap();
    let b = c.bank_book(bank, FROM, TO).await.unwrap();
    assert_eq!(b.uncleared_deposits, 0);
    assert_eq!(b.balance_bank, 380_000 + 120_000);
    // a bank date after the statement date still counts as uncleared
    let b = c.bank_book(bank, FROM, "2024-04-02").await.unwrap();
    assert_eq!(b.uncleared_deposits, 500_000);

    c.save_cheque(Cheque {
        id: None,
        ledger_id: bank,
        kind: "Issued".into(),
        number: "000123".into(),
        date: "2024-04-05".into(),
        amount: 120_000,
        party: "Landlord".into(),
        status: "Pending".into(),
        voucher_id: Some(p),
    })
    .await
    .unwrap();
    assert!(c
        .save_cheque(Cheque {
            id: None,
            ledger_id: bank,
            kind: "Issued".into(),
            number: "000123".into(),
            date: "2024-04-06".into(),
            amount: 1,
            party: String::new(),
            status: "Pending".into(),
            voucher_id: None
        })
        .await
        .is_err());

    c.set_lock_date(Some("2024-04-30".into())).await.unwrap();
    assert!(c
        .save_voucher(plain(rec, "2024-04-10", &[(bank, 100), (cash, -100)]))
        .await
        .is_err());
    assert!(c.cancel_voucher(p, "x").await.is_err());
    c.save_voucher(plain(rec, "2024-05-01", &[(bank, 100), (cash, -100)]))
        .await
        .unwrap();
}

#[tokio::test]
async fn edge_cases() {
    let (_d, c) = setup().await;
    let bank = ledger_with(&c, "ICICI", "Bank Accounts", serde_json::json!({})).await;
    let cash = cash(&c).await;
    let rec = vtype(&c, "Receipt").await;
    let a = c
        .save_voucher(plain(rec, "2024-04-02", &[(bank, 1_000), (cash, -1_000)]))
        .await
        .unwrap();
    let b = c
        .save_voucher(plain(rec, "2024-04-03", &[(bank, 1_000), (cash, -1_000)]))
        .await
        .unwrap();
    // two equal amounts, two statement lines: each book entry is used once
    let st = parse_statement(
        "Date,Narration,Amount\n2024-04-03,X,10.00\n2024-04-04,Y,10.00\n2024-04-04,Z,10.00\n",
    )
    .unwrap();
    let m = c.match_statement(bank, st, 3).await.unwrap();
    let ids: Vec<_> = m.iter().map(|x| x.voucher_id).collect();
    assert_eq!(ids, vec![Some(b), Some(a), None]);
    // reconciliation survives altering the voucher
    c.set_bank_date(a, bank, Some("2024-04-03".into()))
        .await
        .unwrap();
    let mut alt = plain(rec, "2024-04-02", &[(bank, 2_000), (cash, -2_000)]);
    alt.id = Some(a);
    c.save_voucher(alt).await.unwrap();
    let book = c.bank_book(bank, FROM, TO).await.unwrap();
    assert_eq!(
        book.rows
            .iter()
            .find(|r| r.voucher_id == a)
            .unwrap()
            .bank_date
            .as_deref(),
        Some("2024-04-03")
    );
    // cancelled vouchers drop out of the bank book
    c.cancel_voucher(b, "t").await.unwrap();
    assert_eq!(c.bank_book(bank, FROM, TO).await.unwrap().rows.len(), 1);
    // bad inputs
    assert!(c
        .set_bank_date(a, cash, Some("2024-04-03".into()))
        .await
        .is_err());
    assert!(c
        .set_bank_date(a, bank, Some("03/04/2024".into()))
        .await
        .is_err());
    assert!(c.bank_book(bank, TO, FROM).await.is_err());
    assert!(c.set_lock_date(Some("not a date".into())).await.is_err());
    // moving a voucher INTO a locked period is refused
    c.set_lock_date(Some("2024-04-01".into())).await.unwrap();
    let mut mv = plain(rec, "2024-04-01", &[(bank, 2_000), (cash, -2_000)]);
    mv.id = Some(a);
    assert!(c.save_voucher(mv).await.is_err());
    c.set_lock_date(None).await.unwrap();
}

#[test]
fn statement_formats() {
    assert!(parse_statement("").is_err());
    assert!(parse_statement("Date,Narration\n1/1/2024,x").is_err());
    let l = parse_statement("\u{feff}Txn Date,Remarks,Withdrawal Amt.,Deposit Amt.,Balance\n05-Apr-2024,A,\"1,00,000.00\",,9\n").unwrap();
    assert_eq!(l[0].amount, -10_000_000);
    assert!(parse_statement("Date,Debit,Credit\n01/04/2024,1.234,\n").is_err());
}
