mod common;
use common::*;

#[tokio::test]
async fn purchases_on_a_blocked_ledger_get_no_input_credit() {
    let (_d, c) = setup().await;
    let supplier = ledger_with(
        &c,
        "Delhi Supplier",
        "Sundry Creditors",
        serde_json::json!({"state_code": "07"}),
    )
    .await;
    let supplier2 = ledger_with(
        &c,
        "Mumbai Supplier",
        "Sundry Creditors",
        serde_json::json!({"state_code": "07"}),
    )
    .await;
    let goods = ledger_with(&c, "Purchases", "Purchase Accounts", serde_json::json!({})).await;
    let cars = ledger_with(
        &c,
        "Motor Car Purchases",
        "Purchase Accounts",
        serde_json::json!({"itc_blocked": true}),
    )
    .await;
    // 10,000 @ 18% on both: IGST 1,800 each (inter-state)
    invoice(
        &c,
        "Purchase",
        "2024-05-01",
        supplier,
        goods,
        1_000_000,
        1800,
    )
    .await;
    invoice(
        &c,
        "Purchase",
        "2024-05-02",
        supplier2,
        cars,
        1_000_000,
        1800,
    )
    .await;
    let g3 = c.gstr3b("2024-05-01", "2024-05-31").await.unwrap();
    assert_eq!(
        (g3.itc_other.taxable, g3.itc_other.igst),
        (1_000_000, 180_000)
    );
    assert_eq!(
        (g3.itc_blocked.taxable, g3.itc_blocked.igst),
        (1_000_000, 180_000)
    );
    assert_eq!(
        g3.itc_net.igst, 180_000,
        "only the eligible purchase gives credit"
    );

    // a return of the blocked purchase reduces the blocked total, not the credit
    invoice(
        &c,
        "Debit Note",
        "2024-05-03",
        supplier2,
        cars,
        500_000,
        1800,
    )
    .await;
    let g3 = c.gstr3b("2024-05-01", "2024-05-31").await.unwrap();
    assert_eq!(g3.itc_blocked.igst, 90_000);
    assert_eq!(g3.itc_net.igst, 180_000);

    // the flag is on the ledger and can be switched off
    assert!(
        c.ledgers()
            .await
            .unwrap()
            .iter()
            .find(|l| l.id == cars)
            .unwrap()
            .itc_blocked
    );
}

#[tokio::test]
async fn exempt_use_credit_is_reversed_in_full_and_common_credit_by_exempt_turnover_share() {
    let (_d, c) = setup().await;
    let party = |n: &'static str, g: &'static str| (n, g);
    let mut ids = vec![];
    for (n, g) in [
        party("Cust A", "Sundry Debtors"),
        party("Cust B", "Sundry Debtors"),
        party("Sup 1", "Sundry Creditors"),
        party("Sup 2", "Sundry Creditors"),
        party("Sup 3", "Sundry Creditors"),
    ] {
        ids.push(ledger_with(&c, n, g, serde_json::json!({"state_code": "07"})).await);
    }
    let taxable_sales = ledger_with(&c, "Sales", "Sales Accounts", serde_json::json!({})).await;
    let exempt_sales = ledger_with(
        &c,
        "Exempt Sales",
        "Sales Accounts",
        serde_json::json!({"tax_nature": "Exempt"}),
    )
    .await;
    let normal = ledger_with(
        &c,
        "Normal Purchases",
        "Purchase Accounts",
        serde_json::json!({}),
    )
    .await;
    let exempt_use = ledger_with(
        &c,
        "Exempt Use Purchases",
        "Purchase Accounts",
        serde_json::json!({"itc_use": "Exempt"}),
    )
    .await;
    let common = ledger_with(
        &c,
        "Common Purchases",
        "Purchase Accounts",
        serde_json::json!({"itc_use": "Common"}),
    )
    .await;
    // turnover: 10,000 taxable and 10,000 exempt -> exempt share 50%
    invoice(
        &c,
        "Sales",
        "2024-05-01",
        ids[0],
        taxable_sales,
        1_000_000,
        1800,
    )
    .await;
    invoice(
        &c,
        "Sales",
        "2024-05-02",
        ids[1],
        exempt_sales,
        1_000_000,
        0,
    )
    .await;
    // inputs: 10,000 @ 18% each => IGST 1,800 per purchase
    invoice(
        &c,
        "Purchase",
        "2024-05-03",
        ids[2],
        normal,
        1_000_000,
        1800,
    )
    .await;
    invoice(
        &c,
        "Purchase",
        "2024-05-04",
        ids[3],
        exempt_use,
        1_000_000,
        1800,
    )
    .await;
    invoice(
        &c,
        "Purchase",
        "2024-05-05",
        ids[4],
        common,
        1_000_000,
        1800,
    )
    .await;
    let g = c.gstr3b("2024-05-01", "2024-05-31").await.unwrap();
    assert_eq!(g.itc_other.igst, 540_000);
    assert_eq!(g.itc_reversed.igst, 180_000 + 90_000);
    assert_eq!(g.itc_net.igst, 270_000);

    // no exempt turnover in another month -> common credit is not reversed, exempt-use still is
    invoice(
        &c,
        "Purchase",
        "2024-06-03",
        ids[2],
        common,
        1_000_000,
        1800,
    )
    .await;
    let g = c.gstr3b("2024-06-01", "2024-06-30").await.unwrap();
    assert_eq!(g.itc_reversed.igst, 0);
    assert_eq!(g.itc_net.igst, 180_000);
    assert!(c.save_ledger(serde_json::from_value(serde_json::json!({"id": null, "name": "Bad", "group_id": group(&c, "Purchase Accounts").await, "tax_type": null, "itc_use": "Weird"})).unwrap()).await.is_err());
}
