mod common;
use common::*;
use techomato_store::*;

fn emp(name: &str, gross: i64, bp: i64) -> EmployeeInput {
    EmployeeInput {
        id: None,
        name: name.into(),
        monthly_gross: gross,
        deduction_bp: bp,
        active: true,
    }
}

#[tokio::test]
async fn payroll_run_posts_balanced_journal_prorates_and_runs_once() {
    let (_d, c) = setup().await;
    let exp = ledger_with(&c, "Salaries", "Indirect Expenses", serde_json::json!({})).await;
    let pay = ledger_with(
        &c,
        "Salary Payable",
        "Current Liabilities",
        serde_json::json!({}),
    )
    .await;
    let ded = ledger_with(
        &c,
        "PF Payable",
        "Current Liabilities",
        serde_json::json!({}),
    )
    .await;
    let a = c.save_employee(emp("Asha", 3_000_000, 1200)).await.unwrap(); // 30,000.00, 12%
    c.save_employee(emp("Ravi", 1_500_000, 0)).await.unwrap();
    assert!(c.save_employee(emp("asha", 1, 0)).await.is_err()); // duplicate, case-insensitive

    // November 2024 has 30 days: Asha unpaid 3 days -> 27/30 of 30,000.00 = 27,000.00; PF 12% = 3,240.00
    let vid = c
        .run_payroll("2024-11", exp, pay, ded, &[(a, 3)])
        .await
        .unwrap();
    let v = c.voucher(vid).await.unwrap();
    assert_eq!(v.date, "2024-11-30");
    assert_eq!(v.lines.iter().map(|l| l.amount).sum::<i64>(), 0);
    let amt = |id: i64| v.lines.iter().find(|l| l.ledger_id == id).unwrap().amount;
    assert_eq!(amt(exp), 4_200_000); // 27,000 + 15,000
    assert_eq!(amt(ded), -324_000);
    assert_eq!(amt(pay), -3_876_000);
    let lines = c.payroll_lines("2024-11").await.unwrap();
    assert_eq!(
        lines
            .iter()
            .map(|l| (l.name.as_str(), l.gross, l.deduction))
            .collect::<Vec<_>>(),
        vec![("Asha", 2_700_000, 324_000), ("Ravi", 1_500_000, 0)]
    );

    assert!(c.run_payroll("2024-11", exp, pay, ded, &[]).await.is_err()); // once per month
    assert!(c
        .run_payroll("2024-12", exp, pay, ded, &[(a, 32)])
        .await
        .is_err()); // > days in month
    assert!(c.run_payroll("2024-13", exp, pay, ded, &[]).await.is_err());

    // cancelling the voucher frees the month
    c.cancel_voucher(vid, "wrong days").await.unwrap();
    c.run_payroll("2024-11", exp, pay, ded, &[]).await.unwrap();
    assert_eq!(c.payroll_runs().await.unwrap().len(), 1);
}
