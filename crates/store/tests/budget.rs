mod common;
use common::*;

#[tokio::test]
async fn budget_vs_actual_for_expense_and_income() {
    let (_d, c) = setup().await;
    let cash = cash(&c).await;
    let rent = ledger_with(&c, "Rent", "Indirect Expenses", serde_json::json!({})).await;
    let sales = ledger_with(&c, "Sales A", "Sales Accounts", serde_json::json!({})).await;
    let (pay, rec) = (vtype(&c, "Payment").await, vtype(&c, "Receipt").await);
    c.save_voucher(plain(pay, "2024-07-01", &[(rent, 30_000), (cash, -30_000)]))
        .await
        .unwrap();
    c.save_voucher(plain(
        rec,
        "2024-08-01",
        &[(cash, 90_000), (sales, -90_000)],
    ))
    .await
    .unwrap();
    // outside the year: must not count
    c.save_voucher(plain(pay, "2025-05-01", &[(rent, 5_000), (cash, -5_000)]))
        .await
        .unwrap();

    c.save_budget(rent, "2024-09-09", 50_000).await.unwrap();
    c.save_budget(sales, "2024-09-09", 200_000).await.unwrap();
    let r = c.budget_report("2025-01-01").await.unwrap();
    let rent_row = r.iter().find(|x| x.name == "Rent").unwrap();
    assert_eq!((rent_row.budget, rent_row.actual), (50_000, 30_000));
    let s = r.iter().find(|x| x.name == "Sales A").unwrap();
    assert_eq!((s.budget, s.actual), (200_000, 90_000));
    // next year has no budgets
    assert!(c.budget_report("2025-06-01").await.unwrap().is_empty());

    // update, then 0 removes
    c.save_budget(rent, "2024-09-09", 60_000).await.unwrap();
    assert_eq!(
        c.budget_report("2024-09-09")
            .await
            .unwrap()
            .iter()
            .find(|x| x.name == "Rent")
            .unwrap()
            .budget,
        60_000
    );
    c.save_budget(rent, "2024-09-09", 0).await.unwrap();
    assert_eq!(c.budget_report("2024-09-09").await.unwrap().len(), 1);
}

#[tokio::test]
async fn budgets_only_on_income_expense_ledgers_and_never_negative() {
    let (_d, c) = setup().await;
    let cash = cash(&c).await;
    assert!(c.save_budget(cash, "2024-09-09", 100).await.is_err());
    let rent = ledger_with(&c, "Rent", "Indirect Expenses", serde_json::json!({})).await;
    assert!(c.save_budget(rent, "2024-09-09", -1).await.is_err());
}
