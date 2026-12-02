//! GST hardening: dated rate master, supply natures, reverse charge, zero-rated supplies,
//! GSTR-1 sections and JSON, GSTR-3B tables and ITC utilisation.
mod common;
use common::*;
use techomato_engine::voucher::InvoiceItem;
use techomato_store::*;

async fn gst_company() -> (tempfile::TempDir, Company) {
    let dir = tempfile::tempdir().unwrap();
    let mut i = info();
    i.gstin = "27AAPFU0939F1ZV".into(); // Maharashtra
    let c = Company::create(&dir.path().join("g.tacc"), i)
        .await
        .unwrap();
    (dir, c)
}

fn rate(hsn: &str, bp: i64, cess: i64, from: &str) -> GstRate {
    GstRate {
        id: None,
        hsn: hsn.into(),
        description: String::new(),
        rate_bp: bp,
        cess_bp: cess,
        effective_from: from.into(),
    }
}

struct Inv<'a> {
    kind: &'a str,
    date: &'a str,
    party: i64,
    ledger: i64,
    taxable: i64,
    rate_bp: u32,
    rcm: bool,
    supply: &'a str,
}

async fn post(c: &Company, i: Inv<'_>) -> Result<i64> {
    c.save_voucher(VoucherInput {
        invoice: Some(InvoiceInput {
            party_ledger_id: i.party,
            place_of_supply: String::new(),
            reverse_charge: i.rcm,
            supply_kind: i.supply.into(),
            items: vec![InvoiceItem {
                ledger_id: i.ledger,
                taxable: i.taxable,
                rate_bp: i.rate_bp,
                cess_bp: 0,
            }],
        }),
        ..plain(vtype(c, i.kind).await, i.date, &[])
    })
    .await
}

#[tokio::test]
async fn rate_master_is_dated_and_most_specific() {
    let (_d, c) = gst_company().await;
    c.save_gst_rate(rate("84", 1800, 0, "2024-04-01"))
        .await
        .unwrap();
    c.save_gst_rate(rate("8471", 1200, 0, "2024-04-01"))
        .await
        .unwrap();
    c.save_gst_rate(rate("8471", 500, 100, "2024-10-01"))
        .await
        .unwrap();
    assert!(
        c.save_gst_rate(rate("8471", 1800, 0, "2024-10-01"))
            .await
            .is_err(),
        "same HSN + date"
    );
    assert!(
        c.save_gst_rate(rate("84A1", 1800, 0, "2024-10-01"))
            .await
            .is_err(),
        "digits only"
    );
    assert_eq!(
        c.rate_for_hsn("847130", "2024-06-01").await.unwrap(),
        Some((1200, 0))
    );
    assert_eq!(
        c.rate_for_hsn("847130", "2024-11-01").await.unwrap(),
        Some((500, 100))
    );
    assert_eq!(
        c.rate_for_hsn("8401", "2024-06-01").await.unwrap(),
        Some((1800, 0))
    );
    assert_eq!(c.rate_for_hsn("8471", "2024-03-31").await.unwrap(), None);

    // Item invoices pick up the dated rate (and cess) instead of the item's own rate.
    let sales = ledger_with(&c, "Sales", "Sales Accounts", serde_json::json!({})).await;
    let cust = ledger_with(&c, "Cust", "Sundry Debtors", serde_json::json!({})).await;
    let nos = c.units().await.unwrap()[0].id;
    let item = c.save_stock_item(serde_json::from_value(serde_json::json!({
        "id": null, "name": "Laptop", "group_id": null, "unit_id": nos, "hsn": "847130", "gst_rate_bp": 2800, "opening_qty": 10_000, "opening_value": 100_000
    })).unwrap()).await.unwrap();
    let line = |d: i64| StockLine {
        item_id: item,
        godown_id: 1,
        qty: 1_000,
        rate: d,
        ledger_id: Some(sales),
        gst_rate_bp: None,
    };
    let v = c
        .save_voucher(VoucherInput {
            invoice: Some(InvoiceInput {
                party_ledger_id: cust,
                place_of_supply: String::new(),
                reverse_charge: false,
                supply_kind: "Regular".into(),
                items: vec![],
            }),
            stock: vec![line(100_000)],
            ..plain(vtype(&c, "Sales").await, "2024-11-05", &[])
        })
        .await
        .unwrap();
    let g = &c.voucher(v).await.unwrap().gst[0];
    assert_eq!(
        (g.rate_bp, g.cess_bp, g.cgst, g.cess),
        (500, 100, 2_500, 1_000)
    );
    assert_eq!(
        c.rate_for_item(item, "2024-06-01").await.unwrap(),
        (1200, 0)
    );
}

#[tokio::test]
async fn natures_reverse_charge_and_zero_rated() {
    let (_d, c) = gst_company().await;
    let sales = ledger_with(&c, "Sales", "Sales Accounts", serde_json::json!({})).await;
    let exempt_sales = ledger_with(
        &c,
        "Exempt Sales",
        "Sales Accounts",
        serde_json::json!({ "tax_nature": "Exempt" }),
    )
    .await;
    let freight = ledger_with(&c, "Freight", "Purchase Accounts", serde_json::json!({})).await;
    let local = ledger_with(
        &c,
        "Local Customer",
        "Sundry Debtors",
        serde_json::json!({}),
    )
    .await;
    let registered = ledger_with(
        &c,
        "Registered Co",
        "Sundry Debtors",
        serde_json::json!({ "gstin": "27AAPFU0939F1ZV" }),
    )
    .await;
    let delhi = ledger_with(
        &c,
        "Delhi Retail",
        "Sundry Debtors",
        serde_json::json!({ "state_code": "07" }),
    )
    .await;
    let foreign = ledger_with(
        &c,
        "Overseas Buyer",
        "Sundry Debtors",
        serde_json::json!({}),
    )
    .await;
    let transporter =
        ledger_with(&c, "Truck Owner", "Sundry Creditors", serde_json::json!({})).await;
    let base = |kind, date, party, ledger, taxable, rate_bp| Inv {
        kind,
        date,
        party,
        ledger,
        taxable,
        rate_bp,
        rcm: false,
        supply: "Regular",
    };

    // Exempt ledger cannot carry a rate; at 0% it books as exempt.
    assert!(post(
        &c,
        base("Sales", "2024-08-02", local, exempt_sales, 50_000, 500)
    )
    .await
    .is_err());
    post(
        &c,
        base("Sales", "2024-08-02", local, exempt_sales, 50_000, 0),
    )
    .await
    .unwrap();

    // Reverse charge purchase: party gets only the taxable value; tax shows in 3.1(d) and 4(A)(3).
    let rcm = post(
        &c,
        Inv {
            rcm: true,
            ..base("Purchase", "2024-08-03", transporter, freight, 100_000, 500)
        },
    )
    .await
    .unwrap();
    let d = c.voucher(rcm).await.unwrap();
    assert!(d.reverse_charge);
    assert_eq!(d.lines[0].amount, -100_000);
    assert_eq!(d.lines.len(), 2, "no tax lines posted");

    // Export under LUT: no tax, POS 96. Export with IGST: IGST even for a local party.
    let lut = post(
        &c,
        Inv {
            supply: "ExportLut",
            ..base("Sales", "2024-08-04", foreign, sales, 200_000, 1800)
        },
    )
    .await
    .unwrap();
    assert_eq!(c.voucher(lut).await.unwrap().place_of_supply, "96");
    assert_eq!(c.voucher(lut).await.unwrap().lines[0].amount, 200_000);
    let wpay = post(
        &c,
        Inv {
            supply: "ExportWithTax",
            ..base("Sales", "2024-08-04", local, sales, 100_000, 1800)
        },
    )
    .await
    .unwrap();
    assert_eq!(c.voucher(wpay).await.unwrap().gst[0].igst, 18_000);
    assert!(post(
        &c,
        Inv {
            supply: "ExportLut",
            ..base("Purchase", "2024-08-04", transporter, freight, 1_000, 0)
        }
    )
    .await
    .is_err());
    assert!(post(
        &c,
        Inv {
            supply: "ExportLut",
            rcm: true,
            ..base("Sales", "2024-08-04", foreign, sales, 1_000, 0)
        }
    )
    .await
    .is_err());

    // SEZ to a registered unit with IGST; B2B intra; B2C large vs small (threshold by date).
    post(
        &c,
        Inv {
            supply: "SezWithTax",
            ..base("Sales", "2024-08-05", registered, sales, 300_000, 1800)
        },
    )
    .await
    .unwrap();
    post(
        &c,
        base("Sales", "2024-08-05", registered, sales, 100_000, 1800),
    )
    .await
    .unwrap();
    post(
        &c,
        base("Sales", "2024-08-06", delhi, sales, 10_000_000, 1800),
    )
    .await
    .unwrap(); // 1,18,000 > 1 lakh (Aug 2024) => B2CL
    post(&c, base("Sales", "2024-08-07", local, sales, 50_000, 1200))
        .await
        .unwrap();
    // Credit note to the registered customer.
    post(
        &c,
        base("Credit Note", "2024-08-20", registered, sales, 10_000, 1800),
    )
    .await
    .unwrap();

    let g1 = c.gstr1("2024-08-01", "2024-08-31").await.unwrap();
    assert_eq!(g1.b2b.len(), 2);
    assert!(g1
        .b2b
        .iter()
        .any(|r| r.supply_kind == "SezWithTax" && r.igst == 54_000));
    assert_eq!(g1.b2cl.len(), 1);
    assert_eq!(g1.b2cl[0].invoice_value, 11_800_000);
    assert_eq!(g1.b2cs.len(), 1);
    assert_eq!(
        (g1.b2cs[0].totals.taxable, g1.b2cs[0].totals.cgst),
        (50_000, 3_000)
    );
    assert_eq!(g1.exp.len(), 2);
    assert_eq!(g1.notes.len(), 1);
    assert_eq!(g1.notes[0].taxable, -10_000);
    assert_eq!(g1.nil.len(), 1);
    assert_eq!((g1.nil[0].code, g1.nil[0].exempt), ("INTRAB2C", 50_000));

    // The same B2C inter-state invoice before Aug 2024 is below the old Rs 2.5 lakh threshold.
    post(
        &c,
        base("Sales", "2024-07-06", delhi, sales, 10_000_000, 1800),
    )
    .await
    .unwrap();
    let july = c.gstr1("2024-07-01", "2024-07-31").await.unwrap();
    assert!(july.b2cl.is_empty());
    assert!(july.b2cs[0].inter_state);

    let g3 = c.gstr3b("2024-08-01", "2024-08-31").await.unwrap();
    assert_eq!(g3.outward_nil_exempt, 50_000);
    assert_eq!(g3.outward_zero_rated.taxable, 200_000 + 100_000 + 300_000);
    assert_eq!(g3.outward_zero_rated.igst, 18_000 + 54_000);
    assert_eq!(g3.inward_reverse_charge.taxable, 100_000);
    assert_eq!(
        (g3.inward_reverse_charge.cgst, g3.reverse_charge_cash.sgst),
        (2_500, 2_500)
    );
    assert_eq!(g3.itc_reverse_charge.cgst, 2_500);
    // Outward taxable: B2B 1,000 + B2CL 1,00,000 + B2CS 500 - credit note 100.
    assert_eq!(
        g3.outward_taxable.taxable,
        100_000 + 10_000_000 + 50_000 - 10_000
    );

    // JSON: one month only; shape of the main sections.
    assert!(c.gstr1_json("2024-07-01", "2024-08-31").await.is_err());
    let (j, warnings) = c.gstr1_json("2024-08-01", "2024-08-31").await.unwrap();
    assert_eq!(j["gstin"], "27AAPFU0939F1ZV");
    assert_eq!(j["fp"], "082024");
    let b2b = j["b2b"].as_array().unwrap();
    assert_eq!(b2b[0]["ctin"], "27AAPFU0939F1ZV");
    let invs = b2b[0]["inv"].as_array().unwrap();
    assert!(invs
        .iter()
        .any(|i| i["inv_typ"] == "SEWP" && i["val"] == 3540.0));
    assert!(invs.iter().any(|i| i["inv_typ"] == "R"
        && i["idt"] == "05-08-2024"
        && i["itms"][0]["itm_det"]["camt"] == 90.0));
    assert_eq!(j["b2cl"][0]["pos"], "07");
    assert_eq!(j["b2cs"][0]["sply_ty"], "INTRA");
    let exp = j["exp"].as_array().unwrap();
    assert!(exp.iter().any(|e| e["exp_typ"] == "WOPAY"));
    assert_eq!(j["cdnr"][0]["nt"][0]["ntty"], "C");
    assert_eq!(j["cdnr"][0]["nt"][0]["itms"][0]["itm_det"]["txval"], 100.0);
    assert_eq!(j["nil"]["inv"][0]["sply_ty"], "INTRAB2C");
    assert!(warnings.iter().any(|w| w.contains("HSN")), "{warnings:?}");
}
