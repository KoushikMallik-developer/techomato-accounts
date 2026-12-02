//! Inventory: item invoices, stock journal, negative stock, valuation into P&L/BS, HSN.
mod common;
use common::*;
use techomato_store::*;

fn item_line(item: i64, godown: i64, qty: i64, rate: i64, ledger: Option<i64>) -> StockLine {
    StockLine {
        item_id: item,
        godown_id: godown,
        qty,
        rate,
        ledger_id: ledger,
        gst_rate_bp: None,
    }
}

async fn item_invoice(
    c: &Company,
    kind: &str,
    date: &str,
    party: i64,
    lines: Vec<StockLine>,
) -> Result<i64> {
    c.save_voucher(VoucherInput {
        invoice: Some(InvoiceInput {
            party_ledger_id: party,
            place_of_supply: String::new(),
            reverse_charge: false,
            supply_kind: "Regular".into(),
            items: vec![],
        }),
        stock: lines,
        ..plain(vtype(c, kind).await, date, &[])
    })
    .await
}

#[tokio::test]
async fn trading_with_stock_values_closing_stock_into_statements() {
    let (_d, c) = setup().await;
    let sales = ledger_with(&c, "Sales", "Sales Accounts", serde_json::json!({})).await;
    let purchases = ledger_with(&c, "Purchases", "Purchase Accounts", serde_json::json!({})).await;
    let customer = ledger_with(&c, "Customer", "Sundry Debtors", serde_json::json!({})).await;
    let supplier = ledger_with(&c, "Supplier", "Sundry Creditors", serde_json::json!({})).await;
    // Opening stock 10 @ 100 = 1,000 is matched by capital so books open balanced.
    ledger_with(
        &c,
        "Capital",
        "Capital Account",
        serde_json::json!({ "opening": -100_000 }),
    )
    .await;

    let nos = c
        .units()
        .await
        .unwrap()
        .into_iter()
        .find(|u| u.symbol == "Nos")
        .unwrap()
        .id;
    let fg = c
        .save_stock_group(None, "Finished Goods", None)
        .await
        .unwrap();
    let widget = c.save_stock_item(serde_json::from_value(serde_json::json!({
        "id": null, "name": "Widget", "group_id": fg, "unit_id": nos, "hsn": "8471", "gst_rate_bp": 1800,
        "opening_qty": 10_000, "opening_value": 100_000, "reorder_level": 8_000
    })).unwrap()).await.unwrap();
    let store2 = c.save_godown(None, "Warehouse 2", None).await.unwrap();

    // Buy 10 @ 120 (GST 18% intra), sell 15 @ 200.
    item_invoice(
        &c,
        "Purchase",
        "2024-04-02",
        supplier,
        vec![item_line(widget, 1, 10_000, 12_000, Some(purchases))],
    )
    .await
    .unwrap();
    let sale = item_invoice(
        &c,
        "Sales",
        "2024-04-03",
        customer,
        vec![item_line(widget, 1, 15_000, 20_000, Some(sales))],
    )
    .await
    .unwrap();
    let d = c.voucher(sale).await.unwrap();
    assert_eq!(d.lines[0].amount, 354_000); // 3,000 + 18%
    assert_eq!(d.stock[0].qty, 15_000);

    // Can't sell more than is in stock (5 left in Main Location).
    let err = item_invoice(
        &c,
        "Sales",
        "2024-04-04",
        customer,
        vec![item_line(widget, 1, 6_000, 20_000, Some(sales))],
    )
    .await
    .unwrap_err();
    assert!(
        err.to_string()
            .contains("Insufficient stock of Widget in Main Location: 5 available, 6 required"),
        "{err}"
    );
    // Missing ledger on an item line is refused.
    assert!(item_invoice(
        &c,
        "Sales",
        "2024-04-04",
        customer,
        vec![item_line(widget, 1, 1_000, 20_000, None)]
    )
    .await
    .is_err());

    // Transfer 2 to Warehouse 2 with a stock journal: quantity moves, value doesn't change.
    let sj = vtype(&c, "Stock Journal").await;
    c.save_voucher(VoucherInput {
        stock: vec![
            item_line(widget, 1, -2_000, 11_000, None),
            item_line(widget, store2, 2_000, 11_000, None),
        ],
        ..plain(sj, "2024-04-05", &[])
    })
    .await
    .unwrap();
    let gd = c.godown_summary(TO).await.unwrap();
    assert_eq!(
        gd.iter()
            .map(|g| (g.godown.as_str(), g.qty))
            .collect::<Vec<_>>(),
        vec![("Main Location", 3_000), ("Warehouse 2", 2_000)]
    );

    // Average cost: (1,000 + 1,200) / 20 = 110 => 5 left = 550.
    let summary = c.stock_summary(FROM, TO).await.unwrap();
    let w = &summary[0];
    assert_eq!((w.opening.qty, w.opening.value), (10_000, 100_000));
    assert_eq!((w.inward_qty, w.outward_qty), (10_000, 15_000)); // transfer legs net out
    assert_eq!((w.closing.qty, w.closing.value), (5_000, 55_000));

    // P&L: sales 3,000 - purchases 1,200 - opening 1,000 + closing 550 = 1,350 gross profit.
    let pl = c.profit_and_loss(FROM, TO).await.unwrap();
    assert_eq!(pl.gross_profit, 135_000);
    let bs = c.balance_sheet(FROM, TO).await.unwrap();
    assert!(bs
        .assets
        .iter()
        .any(|i| i.name == "Closing Stock" && i.amount == 55_000));
    assert!(
        !bs.liabilities
            .iter()
            .any(|i| i.name.starts_with("Difference")),
        "{:?}",
        bs.liabilities
    );
    assert_eq!(bs.total_assets, bs.total_liabilities);

    // FIFO values the remaining 5 at the latest purchase rate (120) = 600.
    let mut fifo: StockItemInput = serde_json::from_value(serde_json::json!({
        "id": widget, "name": "Widget", "group_id": fg, "unit_id": nos, "hsn": "8471", "gst_rate_bp": 1800,
        "valuation": "FIFO", "opening_qty": 10_000, "opening_value": 100_000
    })).unwrap();
    c.save_stock_item(fifo.clone()).await.unwrap();
    assert_eq!(
        c.stock_summary(FROM, TO).await.unwrap()[0].closing.value,
        60_000
    );
    fifo.valuation = "LIFO".into();
    assert!(c.save_stock_item(fifo).await.is_err());

    // HSN summary from item invoices.
    let g1 = c.gstr1(FROM, TO).await.unwrap();
    let h = &g1.hsn[0];
    assert_eq!(
        (h.hsn.as_str(), h.unit.as_str(), h.qty, h.taxable, h.cgst),
        ("8471", "NOS", 15_000, 300_000, 27_000)
    );

    // Item movement register and used items can't be deleted.
    assert_eq!(c.item_vouchers(widget, FROM, TO).await.unwrap().len(), 4);
    assert!(c.delete_stock_item(widget).await.is_err());

    // Cancelling the sale returns the stock.
    c.cancel_voucher(sale, "returned").await.unwrap();
    assert_eq!(
        c.stock_summary(FROM, TO).await.unwrap()[0].closing.qty,
        20_000
    );
}

#[tokio::test]
async fn stock_journal_rules() {
    let (_d, c) = setup().await;
    let nos = c.units().await.unwrap()[0].id;
    let item = c
        .save_stock_item(
            serde_json::from_value(
                serde_json::json!({"id": null, "name": "Bolt", "group_id": null, "unit_id": nos}),
            )
            .unwrap(),
        )
        .await
        .unwrap();
    let sj = vtype(&c, "Stock Journal").await;
    // Production into stock (inward only) is allowed; outward beyond stock is not.
    c.save_voucher(VoucherInput {
        stock: vec![item_line(item, 1, 5_000, 1_000, None)],
        ..plain(sj, "2024-04-01", &[])
    })
    .await
    .unwrap();
    assert!(c
        .save_voucher(VoucherInput {
            stock: vec![item_line(item, 1, -6_000, 1_000, None)],
            ..plain(sj, "2024-04-02", &[])
        })
        .await
        .is_err());
    assert!(
        c.save_voucher(plain(sj, "2024-04-02", &[])).await.is_err(),
        "empty stock journal"
    );
    // Item lines on a payment are refused.
    let pay = vtype(&c, "Payment").await;
    let cash = cash(&c).await;
    let exp = ledger_with(&c, "Exp", "Indirect Expenses", serde_json::json!({})).await;
    assert!(c
        .save_voucher(VoucherInput {
            stock: vec![item_line(item, 1, 1_000, 1_000, None)],
            ..plain(pay, "2024-04-02", &[(exp, 100), (cash, -100)])
        })
        .await
        .is_err());
    // Unit/group name uniqueness.
    assert!(c.save_unit(None, "nos", "dup", 0, "").await.is_err());
    let g = c.save_stock_group(None, "A", None).await.unwrap();
    let b = c.save_stock_group(None, "B", Some(g)).await.unwrap();
    assert!(
        c.save_stock_group(Some(g), "A", Some(b)).await.is_err(),
        "cycle"
    );
}
