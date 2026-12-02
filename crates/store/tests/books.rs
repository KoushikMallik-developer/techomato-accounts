//! End-to-end accounting scenarios against a real company file.
use techomato_engine::voucher::{InvoiceItem, Line};
use techomato_migration::tally_xml;
use techomato_store::*;

fn info() -> CompanyInfo {
    CompanyInfo {
        name: "Test Traders".into(),
        mailing_name: String::new(),
        address: String::new(),
        state_code: "27".into(),
        country: "India".into(),
        gstin: String::new(),
        pan: String::new(),
        email: String::new(),
        phone: String::new(),
        fy_start: "2024-04-01".into(),
        books_from: "2024-04-01".into(),
        currency: "INR".into(),
    }
}

async fn setup() -> (tempfile::TempDir, Company) {
    let dir = tempfile::tempdir().unwrap();
    let c = Company::create(&dir.path().join("t.tacc"), info())
        .await
        .unwrap();
    (dir, c)
}

async fn group(c: &Company, name: &str) -> i64 {
    c.groups()
        .await
        .unwrap()
        .into_iter()
        .find(|g| g.name == name)
        .unwrap()
        .id
}

async fn ledger(c: &Company, name: &str, group_name: &str, opening: i64, gstin: &str) -> i64 {
    c.save_ledger(serde_json::from_value(serde_json::json!({
        "id": null, "name": name, "group_id": group(c, group_name).await, "opening": opening, "gstin": gstin, "tax_type": null
    })).unwrap()).await.unwrap()
}

async fn vtype(c: &Company, name: &str) -> i64 {
    c.voucher_types()
        .await
        .unwrap()
        .into_iter()
        .find(|t| t.name == name)
        .unwrap()
        .id
}

fn plain(type_id: i64, date: &str, lines: &[(i64, i64)]) -> VoucherInput {
    VoucherInput {
        id: None,
        voucher_type_id: type_id,
        number: String::new(),
        date: date.into(),
        reference: String::new(),
        narration: String::new(),
        lines: lines
            .iter()
            .map(|&(ledger_id, amount)| Line { ledger_id, amount })
            .collect(),
        invoice: None,
        bills: vec![],
        stock: vec![],
        cost: vec![],
        forex: vec![],
        extra: Default::default(),
    }
}

const FROM: &str = "2024-04-01";
const TO: &str = "2025-03-31";

#[tokio::test]
async fn trading_cycle_reports_tie_out() {
    let (_d, c) = setup().await;
    let cash = c
        .ledgers()
        .await
        .unwrap()
        .into_iter()
        .find(|l| l.name == "Cash")
        .unwrap()
        .id;
    let capital = ledger(&c, "Owner Capital", "Capital Account", -10_000_000, "").await;
    c.save_ledger(serde_json::from_value(serde_json::json!({"id": null, "name": "Cash", "group_id": group(&c, "Cash-in-Hand").await, "opening": 0, "tax_type": null})).unwrap()).await.unwrap_err();
    // Opening: cash 1,00,000 Dr via alteration of the seeded ledger.
    let cash_group = group(&c, "Cash-in-Hand").await;
    c.save_ledger(serde_json::from_value(serde_json::json!({"id": cash, "name": "Cash", "group_id": cash_group, "opening": 10_000_000, "tax_type": null})).unwrap()).await.unwrap();
    let sales = ledger(&c, "Sales", "Sales Accounts", 0, "").await;
    let purchase = ledger(&c, "Purchases", "Purchase Accounts", 0, "").await;
    let rent = ledger(&c, "Rent", "Indirect Expenses", 0, "").await;
    let local = ledger(&c, "Pune Retail", "Sundry Debtors", 0, "27AAPFU0939F1ZV").await;
    let outside = ledger(&c, "Delhi Supplier", "Sundry Creditors", 0, "").await;
    // Mark Delhi supplier state 07 (unregistered, inter-state)
    let cred = group(&c, "Sundry Creditors").await;
    c.save_ledger(serde_json::from_value(serde_json::json!({"id": outside, "name": "Delhi Supplier", "group_id": cred, "state_code": "07", "tax_type": null})).unwrap()).await.unwrap();

    // Intra-state sale: 10,000 @18% + 5,000 @5%
    let sale = c
        .save_voucher(VoucherInput {
            invoice: Some(InvoiceInput {
                party_ledger_id: local,
                place_of_supply: String::new(),
                reverse_charge: false,
                supply_kind: "Regular".into(),
                items: vec![
                    InvoiceItem {
                        ledger_id: sales,
                        taxable: 1_000_000,
                        rate_bp: 1800,
                        cess_bp: 0,
                    },
                    InvoiceItem {
                        ledger_id: sales,
                        taxable: 500_000,
                        rate_bp: 500,
                        cess_bp: 0,
                    },
                ],
            }),
            ..plain(vtype(&c, "Sales").await, "2024-04-10", &[])
        })
        .await
        .unwrap();
    assert_eq!(c.voucher(sale).await.unwrap().number, "1");
    // Inter-state purchase 20,000 @12% => IGST 2,400
    c.save_voucher(VoucherInput {
        invoice: Some(InvoiceInput {
            party_ledger_id: outside,
            place_of_supply: String::new(),
            reverse_charge: false,
            supply_kind: "Regular".into(),
            items: vec![InvoiceItem {
                ledger_id: purchase,
                taxable: 2_000_000,
                rate_bp: 1200,
                cess_bp: 0,
            }],
        }),
        ..plain(vtype(&c, "Purchase").await, "2024-04-12", &[])
    })
    .await
    .unwrap();
    // Partial receipt from customer 10,000 ; rent payment 3,000
    c.save_voucher(plain(
        vtype(&c, "Receipt").await,
        "2024-04-20",
        &[(cash, 1_000_000), (local, -1_000_000)],
    ))
    .await
    .unwrap();
    let rent_v = c
        .save_voucher(plain(
            vtype(&c, "Payment").await,
            "2024-04-30",
            &[(rent, 300_000), (cash, -300_000)],
        ))
        .await
        .unwrap();
    // Payment that doesn't touch cash/bank is rejected; unbalanced rejected.
    assert!(c
        .save_voucher(plain(
            vtype(&c, "Payment").await,
            "2024-04-30",
            &[(rent, 100), (capital, -100)]
        ))
        .await
        .is_err());
    assert!(c
        .save_voucher(plain(
            vtype(&c, "Journal").await,
            "2024-04-30",
            &[(rent, 100), (capital, -99)]
        ))
        .await
        .is_err());
    // Before books beginning rejected
    assert!(c
        .save_voucher(plain(
            vtype(&c, "Journal").await,
            "2024-03-31",
            &[(rent, 100), (capital, -100)]
        ))
        .await
        .is_err());

    // Trial balance ties
    let tb = c.trial_balance(FROM, TO, None).await.unwrap();
    assert_eq!(tb.iter().map(|r| r.bal.closing).sum::<i64>(), 0);
    assert_eq!(
        tb.iter().map(|r| r.bal.debit).sum::<i64>(),
        tb.iter().map(|r| r.bal.credit).sum::<i64>()
    );

    // P&L: sales 15,000 - purchases 20,000 = GP -5,000 ; rent 3,000 => NP -8,000
    let pl = c.profit_and_loss(FROM, TO).await.unwrap();
    assert_eq!(pl.gross_profit, -500_000);
    assert_eq!(pl.net_profit, -800_000);

    let bs = c.balance_sheet(FROM, TO).await.unwrap();
    assert_eq!(bs.total_assets, bs.total_liabilities);

    // Day Book names the party, not the cash ledger, for receipts/payments
    let db = c.day_book(FROM, TO, None).await.unwrap();
    assert_eq!(
        db.iter()
            .find(|r| r.base_type == "Receipt")
            .unwrap()
            .particulars,
        "Pune Retail"
    );
    assert_eq!(
        db.iter()
            .find(|r| r.base_type == "Payment")
            .unwrap()
            .particulars,
        "Rent"
    );

    // Ledger report: customer 17,050 Dr less 10,000 received = 7,050 Dr
    let lr = c.ledger_report(local, FROM, TO).await.unwrap();
    assert_eq!(lr.closing, 705_000);
    assert_eq!(lr.rows.len(), 2);

    // GST
    let g3 = c.gstr3b(FROM, TO).await.unwrap();
    assert_eq!(g3.outward_taxable.taxable, 1_500_000);
    assert_eq!(
        (g3.outward_taxable.cgst, g3.outward_taxable.sgst),
        (102_500, 102_500)
    );
    assert_eq!(g3.itc_other.igst, 240_000);
    // IGST credit settles CGST and SGST (Rule 88A); 35,000 IGST credit carries forward.
    assert_eq!(
        (g3.payment.from_igst.cgst, g3.payment.from_igst.sgst),
        (102_500, 102_500)
    );
    assert_eq!(
        g3.payment.cash.cgst + g3.payment.cash.sgst + g3.payment.cash.igst,
        0
    );
    assert_eq!(g3.payment.carry_forward.igst, 35_000);
    let g1 = c.gstr1(FROM, TO).await.unwrap();
    assert_eq!(g1.b2b.len(), 2); // one invoice, two rates

    // Cancellation removes effect but keeps the voucher and an audit trail
    c.cancel_voucher(rent_v, "duplicate").await.unwrap();
    assert!(c.voucher(rent_v).await.unwrap().cancelled);
    assert_eq!(
        c.profit_and_loss(FROM, TO).await.unwrap().net_profit,
        -500_000
    );
    assert!(c
        .save_voucher(VoucherInput {
            id: Some(rent_v),
            ..plain(
                vtype(&c, "Payment").await,
                "2024-04-30",
                &[(rent, 1), (cash, -1)]
            )
        })
        .await
        .is_err());
    let audit = c.audit_log(100).await.unwrap();
    assert!(audit
        .iter()
        .any(|a| a.action == "cancel" && a.entity_id == Some(rent_v)));

    // Alteration keeps number and logs prior state
    let rcpt = c
        .day_book(FROM, TO, None)
        .await
        .unwrap()
        .into_iter()
        .find(|r| r.base_type == "Receipt")
        .unwrap();
    c.save_voucher(VoucherInput {
        id: Some(rcpt.id),
        ..plain(
            vtype(&c, "Receipt").await,
            "2024-04-21",
            &[(cash, 400_000), (local, -400_000)],
        )
    })
    .await
    .unwrap();
    assert_eq!(
        c.ledger_report(local, FROM, TO).await.unwrap().closing,
        1_305_000
    );
    assert!(c
        .audit_log(100)
        .await
        .unwrap()
        .iter()
        .any(|a| a.action == "alter" && a.detail.contains("\"lines\"")));

    // Used ledger can't be deleted
    assert!(c.delete_ledger(local).await.is_err());
}

#[tokio::test]
async fn backup_and_restore_preserve_original() {
    let (d, c) = setup().await;
    let target = c.path.clone();
    let bak = d.path().join("backups/t-1.tacc.bak");
    let summary = c.backup(&bak).await.unwrap();
    assert_eq!(summary.name, "Test Traders");
    assert!(
        c.backup(&bak).await.is_err(),
        "never overwrite an existing backup"
    );
    ledger(&c, "After Backup", "Indirect Expenses", 0, "").await;
    c.close().await;

    // Corrupt "backup" is refused and live data untouched
    let junk = d.path().join("junk.bak");
    std::fs::write(&junk, b"not a database").unwrap();
    assert!(restore(&junk, &target).await.is_err());
    let c = Company::open(&target).await.unwrap();
    assert!(c
        .ledgers()
        .await
        .unwrap()
        .iter()
        .any(|l| l.name == "After Backup"));
    c.close().await;

    let kept = restore(&bak, &target).await.unwrap().unwrap();
    assert!(std::path::Path::new(&kept).exists());
    let c = Company::open(&target).await.unwrap();
    assert!(!c
        .ledgers()
        .await
        .unwrap()
        .iter()
        .any(|l| l.name == "After Backup"));
    let (list, bad) = list_companies(d.path()).await.unwrap();
    assert_eq!(
        list.len(),
        1,
        "pre-restore copy must not appear as a company: {bad:?}"
    );
}

#[tokio::test]
async fn tally_import_dry_run_commit_reconcile_and_rerun() {
    let (_d, c) = setup().await;
    let xml = include_str!("../../migration/tests/fixtures/tally_sample.xml")
        // add source closing balances for reconciliation
        .replace(
            "<OPENINGBALANCE>-50000.00</OPENINGBALANCE>",
            "<OPENINGBALANCE>-50000.00</OPENINGBALANCE><CLOSINGBALANCE>-38000.00</CLOSINGBALANCE>",
        );
    let src = tally_xml::parse(&xml, "sample.xml").unwrap();
    let plan = c.plan_import(&src).await.unwrap();
    assert_eq!(
        (plan.groups_new, plan.ledgers_new, plan.vouchers_valid),
        (1, 4, 3)
    );
    // Inventory masters: Nos is seeded, Main Location exists.
    assert_eq!(
        (
            plan.units_new,
            plan.stock_groups_new,
            plan.godowns_new,
            plan.items_new,
            plan.stock_lines
        ),
        (0, 1, 1, 1, 3)
    );
    assert_eq!(plan.ledgers_existing, 1); // Cash is seeded
    assert_eq!(plan.vouchers_skipped_cancelled, 1);
    assert!(plan.errors.is_empty(), "{:?}", plan.errors);
    assert!(
        c.ledgers().await.unwrap().iter().all(|l| l.name != "Rent"),
        "dry run must not write"
    );

    let rep = c.import(&src).await.unwrap();
    assert_eq!(rep.vouchers_imported, 3);
    // Stock: 20 opening - 5 sold = 15, matching Tally's closing quantity and value.
    assert_eq!(rep.items_verified, 1);
    assert!(
        rep.stock_mismatches.is_empty(),
        "{:?}",
        rep.stock_mismatches
    );
    assert!(
        rep.value_differences.is_empty(),
        "{:?}",
        rep.value_differences
    );
    let item = c
        .stock_items()
        .await
        .unwrap()
        .into_iter()
        .find(|i| i.name == "Widget")
        .unwrap();
    assert_eq!(
        (
            item.hsn.as_str(),
            item.gst_rate_bp,
            item.group_name.as_deref(),
            item.valuation.as_str()
        ),
        ("8471", 1800, Some("Finished Goods"), "Avg")
    );
    let godowns = c.godown_summary(TO).await.unwrap();
    assert_eq!(
        godowns
            .iter()
            .map(|g| (g.godown.as_str(), g.qty))
            .collect::<Vec<_>>(),
        vec![("Main Location", 10_000), ("Shop Floor", 5_000)]
    );
    // The imported sale carries its item line, linked to the Sales ledger.
    let sale_id = c
        .day_book(FROM, TO, None)
        .await
        .unwrap()
        .into_iter()
        .find(|r| r.base_type == "Sales")
        .unwrap()
        .id;
    let sale = c.voucher(sale_id).await.unwrap();
    assert_eq!(sale.stock.len(), 1);
    assert_eq!(sale.stock[0].qty, -5_000);
    // Re-saving it without its item lines is refused (stock would silently disappear).
    let mut alter = plain(
        sale.voucher_type_id,
        &sale.date,
        &sale
            .lines
            .iter()
            .map(|l| (l.ledger_id, l.amount))
            .collect::<Vec<_>>(),
    );
    alter.id = Some(sale_id);
    assert!(c
        .save_voucher(alter)
        .await
        .unwrap_err()
        .to_string()
        .contains("item lines"));
    // Cash opening was kept from existing ledger (0), so closing = -12000 vs source 38000 Dr
    assert_eq!(rep.status, "discrepancies");
    assert_eq!(rep.mismatches[0].ledger, "Cash");

    let tb = c.trial_balance(FROM, TO, None).await.unwrap();
    assert_eq!(
        tb.iter().map(|r| r.bal.debit).sum::<i64>(),
        tb.iter().map(|r| r.bal.credit).sum::<i64>()
    );

    // Bill allocations come across: the sale raised bill S-1 for Acme Traders.
    let out = c.outstanding(true, TO).await.unwrap();
    assert_eq!(
        (out[0].ledger.as_str(), out[0].name.as_str(), out[0].pending),
        ("Acme Traders", "S-1", 1_000_000)
    );

    // Rerun is idempotent
    let again = c.plan_import(&src).await.unwrap();
    assert_eq!(
        (
            again.vouchers_valid,
            again.vouchers_duplicate,
            again.ledgers_new
        ),
        (0, 3, 0)
    );
    assert_eq!(again.items_new, 0);
}

#[tokio::test]
async fn tally_stock_quantity_mismatch_is_reported() {
    let (_d, c) = setup().await;
    let xml = include_str!("../../migration/tests/fixtures/tally_sample.xml").replace(
        "<CLOSINGBALANCE> 15 Nos</CLOSINGBALANCE>",
        "<CLOSINGBALANCE> 14 Nos</CLOSINGBALANCE>",
    );
    let src = tally_xml::parse(&xml, "sample.xml").unwrap();
    let rep = c.import(&src).await.unwrap();
    assert_eq!(rep.status, "discrepancies");
    assert_eq!(rep.stock_mismatches[0].item, "Widget");
    assert_eq!(
        (
            rep.stock_mismatches[0].source_qty,
            rep.stock_mismatches[0].imported_qty
        ),
        (14_000, 15_000)
    );
}
