//! Bill-wise accounting: invoices raise bills, receipts settle them, outstanding reconciles.
mod common;
use common::*;
use techomato_engine::bills::{Allocation, RefType};
use techomato_store::*;

fn agst(name: &str, amount: i64) -> Allocation {
    Allocation {
        ref_type: RefType::Agst,
        name: name.into(),
        amount,
        due_date: None,
    }
}

async fn ledger_closing(c: &Company, id: i64, to: &str) -> i64 {
    c.ledger_report(id, FROM, to).await.unwrap().closing
}

#[tokio::test]
async fn invoices_receipts_and_outstanding_reconcile() {
    let (_d, c) = setup().await;
    let cash = cash(&c).await;
    let sales = ledger_with(&c, "Sales", "Sales Accounts", serde_json::json!({})).await;
    let acme = ledger_with(
        &c,
        "Acme",
        "Sundry Debtors",
        serde_json::json!({ "credit_days": 30 }),
    )
    .await;
    assert!(
        c.ledgers()
            .await
            .unwrap()
            .iter()
            .find(|l| l.id == acme)
            .unwrap()
            .bill_wise,
        "party ledgers default to bill-wise"
    );

    // Two invoices raise bills "1" and "2" automatically.
    let inv1 = invoice(&c, "Sales", "2024-04-01", acme, sales, 1_000_000, 1800).await; // 11,800
    invoice(&c, "Sales", "2024-04-15", acme, sales, 500_000, 0).await; // 5,000
    let d1 = c.voucher(inv1).await.unwrap();
    assert_eq!(d1.bills[0].allocations[0].name, "1");
    assert_eq!(
        d1.bills[0].allocations[0].due_date.as_deref(),
        Some("2024-05-01")
    );

    let pending = c.pending_bills(acme, "2024-05-31", None).await.unwrap();
    assert_eq!(
        pending.iter().map(|b| b.pending).collect::<Vec<_>>(),
        vec![1_180_000, 500_000]
    );

    // FIFO suggestion for a 13,000 receipt.
    let s = c
        .suggest_bills(acme, -1_300_000, "2024-05-31", None)
        .await
        .unwrap();
    assert_eq!(s, vec![agst("1", -1_180_000), agst("2", -120_000)]);

    // Receipt with explicit bill-wise details (acme is line 1).
    let rcpt_type = vtype(&c, "Receipt").await;
    let mut r = plain(
        rcpt_type,
        "2024-05-31",
        &[(cash, 1_300_000), (acme, -1_300_000)],
    );
    r.bills = vec![LineBills {
        line: 1,
        allocations: s,
    }];
    let rcpt = c.save_voucher(r).await.unwrap();

    let out = c.outstanding(true, "2024-06-30").await.unwrap();
    assert_eq!(out.len(), 1);
    assert_eq!((out[0].name.as_str(), out[0].pending), ("2", 380_000));
    assert_eq!(out[0].age_days, 76);
    assert_eq!(out[0].overdue_days, 46); // due 15-May (credit 30 days)
    assert_eq!(
        out.iter().map(|r| r.pending).sum::<i64>(),
        ledger_closing(&c, acme, "2024-06-30").await
    );

    // Settling a bill that doesn't exist, or re-raising an existing one, is refused.
    let mut bad = plain(rcpt_type, "2024-06-01", &[(cash, 100), (acme, -100)]);
    bad.bills = vec![LineBills {
        line: 1,
        allocations: vec![agst("99", -100)],
    }];
    assert!(c.save_voucher(bad.clone()).await.is_err());
    bad.bills = vec![LineBills {
        line: 1,
        allocations: vec![Allocation {
            ref_type: RefType::New,
            name: "1".into(),
            amount: -100,
            due_date: None,
        }],
    }];
    assert!(c.save_voucher(bad.clone()).await.is_err());
    // Allocations must add up to the line.
    bad.bills = vec![LineBills {
        line: 1,
        allocations: vec![agst("2", -99)],
    }];
    assert!(c.save_voucher(bad).await.is_err());

    // No details on a bill-wise line => On Account; outstanding still equals the ledger balance.
    c.save_voucher(plain(
        rcpt_type,
        "2024-06-10",
        &[(cash, 50_000), (acme, -50_000)],
    ))
    .await
    .unwrap();
    let out = c.outstanding(true, "2024-06-30").await.unwrap();
    assert!(out
        .iter()
        .any(|r| r.name.is_empty() && r.pending == -50_000));
    assert_eq!(
        out.iter().map(|r| r.pending).sum::<i64>(),
        ledger_closing(&c, acme, "2024-06-30").await
    );

    // Cancelling the receipt re-opens the bills it settled.
    c.cancel_voucher(rcpt, "bounced").await.unwrap();
    let out = c.outstanding(true, "2024-06-30").await.unwrap();
    assert!(out.iter().any(|r| r.name == "1" && r.pending == 1_180_000));
    assert_eq!(
        out.iter().map(|r| r.pending).sum::<i64>(),
        ledger_closing(&c, acme, "2024-06-30").await
    );
}

#[tokio::test]
async fn opening_bills_alteration_and_payables() {
    let (_d, c) = setup().await;
    let cash = cash(&c).await;
    let purchases = ledger_with(&c, "Purchases", "Purchase Accounts", serde_json::json!({})).await;
    let old = ledger_with(
        &c,
        "Old Customer",
        "Sundry Debtors",
        serde_json::json!({ "opening": 500_000 }),
    )
    .await;
    let supplier = ledger_with(&c, "Supplier", "Sundry Creditors", serde_json::json!({})).await;

    // Opening balance is an outstanding bill that can be settled.
    let out = c.outstanding(true, FROM).await.unwrap();
    assert_eq!(
        (out[0].name.as_str(), out[0].pending),
        ("Opening Balance", 500_000)
    );
    let mut r = plain(
        vtype(&c, "Receipt").await,
        "2024-04-10",
        &[(cash, 200_000), (old, -200_000)],
    );
    r.bills = vec![LineBills {
        line: 1,
        allocations: vec![agst("Opening Balance", -200_000)],
    }];
    let rid = c.save_voucher(r.clone()).await.unwrap();
    assert_eq!(
        c.outstanding(true, "2024-04-30").await.unwrap()[0].pending,
        300_000
    );

    // Alteration replaces the allocations (the voucher's own bills are excluded from checks).
    r.id = Some(rid);
    r.lines[0].amount = 500_000;
    r.lines[1].amount = -500_000;
    r.bills[0].allocations[0].amount = -500_000;
    c.save_voucher(r).await.unwrap();
    assert!(c.outstanding(true, "2024-04-30").await.unwrap().is_empty());
    assert_eq!(
        c.voucher(rid).await.unwrap().bills[0].allocations[0].amount,
        -500_000
    );

    // Payables are shown as positive Cr amounts.
    invoice(
        &c,
        "Purchase",
        "2024-04-20",
        supplier,
        purchases,
        100_000,
        1200,
    )
    .await;
    let pay = c.outstanding(false, "2024-04-30").await.unwrap();
    assert_eq!(
        (pay[0].ledger.as_str(), pay[0].name.as_str(), pay[0].pending),
        ("Supplier", "1", 112_000)
    );
}
