mod common;
use common::*;
use techomato_engine::statements::Row;
use techomato_store::*;

struct Books {
    c: Company,
    _d: tempfile::TempDir,
    cash: i64,
    sales: i64,
    rent: i64,
    rec: i64,
    pay: i64,
}

/// FY1 (2024-25): sales 1,000.00 and rent 300.00 -> profit 700.00.  FY2 (2025-26): sales 200.00.
async fn two_years() -> Books {
    let (_d, c) = setup().await;
    let cash = cash(&c).await;
    let sales = ledger_with(&c, "Sales A", "Sales Accounts", serde_json::json!({})).await;
    let rent = ledger_with(&c, "Rent", "Indirect Expenses", serde_json::json!({})).await;
    let rec = vtype(&c, "Receipt").await;
    let pay = vtype(&c, "Payment").await;
    c.save_voucher(plain(
        rec,
        "2024-06-01",
        &[(cash, 100_000), (sales, -100_000)],
    ))
    .await
    .unwrap();
    c.save_voucher(plain(pay, "2024-07-01", &[(rent, 30_000), (cash, -30_000)]))
        .await
        .unwrap();
    c.save_voucher(plain(
        rec,
        "2025-06-01",
        &[(cash, 20_000), (sales, -20_000)],
    ))
    .await
    .unwrap();
    Books {
        c,
        _d,
        cash,
        sales,
        rent,
        rec,
        pay,
    }
}

fn find<'a>(rows: &'a [Row], name: &str) -> Option<&'a Row> {
    rows.iter().find(|r| r.name == name)
}

#[tokio::test]
async fn second_year_resets_profit_and_loss_ledgers_and_carries_profit_forward() {
    let b = two_years().await;
    let c = &b.c;
    let tb1 = c
        .trial_balance("2024-04-01", "2025-03-31", None)
        .await
        .unwrap();
    assert!(
        find(&tb1, "Profit & Loss A/c (brought forward)").is_none(),
        "first year has nothing brought forward"
    );
    assert_eq!(find(&tb1, "Sales Accounts").unwrap().bal.closing, -100_000);

    let tb2 = c
        .trial_balance("2025-04-01", "2026-03-31", None)
        .await
        .unwrap();
    let sales = find(&tb2, "Sales Accounts").unwrap();
    assert_eq!(
        (sales.bal.opening, sales.bal.credit, sales.bal.closing),
        (0, 20_000, -20_000),
        "income restarts at nil"
    );
    assert!(
        find(&tb2, "Indirect Expenses").is_none(),
        "no expense this year"
    );
    let bf = find(&tb2, "Profit & Loss A/c (brought forward)").unwrap();
    assert_eq!(bf.bal.closing, -70_000, "last year's profit, a credit");
    assert_eq!(find(&tb2, "Current Assets").unwrap().bal.opening, 70_000);
    assert_eq!(
        tb2.iter().map(|r| r.bal.closing).sum::<i64>(),
        0,
        "trial balance still totals nil"
    );

    // The balance sheet carries 700 + 200 and never shows an opening-balance difference.
    let bs = c.balance_sheet("2025-04-01", "2026-03-31").await.unwrap();
    assert_eq!(bs.total_assets, bs.total_liabilities);
    assert_eq!(
        bs.liabilities
            .iter()
            .find(|i| i.name == "Profit & Loss A/c")
            .unwrap()
            .amount,
        90_000
    );
    assert!(!bs
        .liabilities
        .iter()
        .any(|i| i.name.starts_with("Difference")));
    // P&L of the year is this year only
    assert_eq!(
        c.profit_and_loss("2025-04-01", "2026-03-31")
            .await
            .unwrap()
            .net_profit,
        20_000
    );
    assert_eq!(
        c.profit_and_loss("2024-04-01", "2025-03-31")
            .await
            .unwrap()
            .net_profit,
        70_000
    );

    // A mid-year period opens with the part of the year before it
    let sep = c
        .trial_balance("2025-09-01", "2025-09-30", None)
        .await
        .unwrap();
    assert_eq!(find(&sep, "Sales Accounts").unwrap().bal.opening, -20_000);
    assert_eq!(sep.iter().map(|r| r.bal.closing).sum::<i64>(), 0);
    let may = c.balance_sheet("2025-05-01", "2025-05-31").await.unwrap();
    assert_eq!(may.total_assets, may.total_liabilities);
    // Ledger report (single P&L ledger) opens at nil in the new year
    let lr = c
        .ledger_report(b.sales, "2025-04-01", "2026-03-31")
        .await
        .unwrap();
    assert_eq!(lr.opening, 0);
}

#[tokio::test]
async fn financial_years_listing_and_close_reopen_rules() {
    let b = two_years().await;
    let c = &b.c;
    let ys = c.financial_years().await.unwrap();
    assert_eq!(
        ys.iter()
            .map(|y| (
                y.start.as_str(),
                y.end.as_str(),
                y.vouchers,
                y.net_profit,
                y.closed
            ))
            .collect::<Vec<_>>(),
        vec![
            ("2024-04-01", "2025-03-31", 2, 70_000, false),
            ("2025-04-01", "2026-03-31", 1, 20_000, false)
        ]
    );

    // order and validity
    assert!(
        c.close_year("2026-03-31").await.is_err(),
        "earlier year must close first"
    );
    assert!(c.close_year("2025-03-30").await.is_err(), "not a year end");
    c.close_year("2025-03-31").await.unwrap();
    assert!(c.close_year("2025-03-31").await.is_err(), "already closed");
    assert_eq!(c.lock_date().await.unwrap().as_deref(), Some("2025-03-31"));

    // closed year is frozen; the next year is open
    assert!(c
        .save_voucher(plain(
            b.rec,
            "2025-03-31",
            &[(b.cash, 100), (b.sales, -100)]
        ))
        .await
        .is_err());
    let v = c.day_book("2024-04-01", "2025-03-31", None).await.unwrap()[0].id;
    assert!(c.cancel_voucher(v, "x").await.is_err());
    c.save_voucher(plain(
        b.rec,
        "2025-07-01",
        &[(b.cash, 100), (b.sales, -100)],
    ))
    .await
    .unwrap();

    let ys = c.financial_years().await.unwrap();
    assert!(ys[0].closed && !ys[1].closed);
    assert_eq!(ys[0].net_profit, 70_000);

    // reopen only the latest closed year; the lock steps back
    c.close_year("2026-03-31").await.unwrap();
    assert_eq!(
        c.financial_years().await.unwrap().len(),
        3,
        "the year after a closed latest year is offered"
    );
    assert!(
        c.reopen_year("2025-03-31").await.is_err(),
        "not the latest closed year"
    );
    c.reopen_year("2026-03-31").await.unwrap();
    assert_eq!(c.lock_date().await.unwrap().as_deref(), Some("2025-03-31"));
    c.reopen_year("2025-03-31").await.unwrap();
    assert_eq!(c.lock_date().await.unwrap(), None);
    c.save_voucher(plain(b.pay, "2024-08-01", &[(b.rent, 100), (b.cash, -100)]))
        .await
        .unwrap();

    // a manual lock beyond the year blocks reopening
    c.close_year("2025-03-31").await.unwrap();
    c.set_lock_date(Some("2025-09-30".into())).await.unwrap();
    assert!(c.reopen_year("2025-03-31").await.is_err());
}

#[tokio::test]
async fn checklist_flags_cash_overdraft_and_unreconciled_bank() {
    let b = two_years().await;
    let c = &b.c;
    assert!(
        c.close_checklist("2025-03-31").await.unwrap().is_empty(),
        "clean books have no warnings"
    );
    let bank = ledger_with(c, "HDFC", "Bank Accounts", serde_json::json!({})).await;
    c.save_voucher(plain(
        b.rec,
        "2024-09-01",
        &[(bank, 5_000), (b.sales, -5_000)],
    ))
    .await
    .unwrap();
    c.save_voucher(plain(
        b.pay,
        "2024-09-02",
        &[(b.rent, 500_000), (b.cash, -500_000)],
    ))
    .await
    .unwrap();
    let w = c.close_checklist("2025-03-31").await.unwrap();
    assert!(
        w.iter()
            .any(|x| x.contains("Cash ledger 'Cash' has a credit balance")),
        "{w:?}"
    );
    assert!(
        w.iter()
            .any(|x| x.contains("1 bank entries are not reconciled")),
        "{w:?}"
    );
    c.set_bank_date(
        c.day_book("2024-09-01", "2024-09-01", None).await.unwrap()[0].id,
        bank,
        Some("2024-09-01".into()),
    )
    .await
    .unwrap();
    assert!(!c
        .close_checklist("2025-03-31")
        .await
        .unwrap()
        .iter()
        .any(|x| x.contains("bank")));
    assert!(c.close_checklist("2025-03-30").await.is_err());
}

#[test]
fn financial_year_helpers() {
    assert_eq!(
        fy_start_of("2024-04-01", "2026-03-31").unwrap(),
        "2025-04-01"
    );
    assert_eq!(fy_end_of("2024-04-01", "2025-04-01").unwrap(), "2026-03-31");
}
