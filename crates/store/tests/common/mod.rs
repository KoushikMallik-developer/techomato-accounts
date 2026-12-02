// Shared helpers for store integration tests.
#![allow(dead_code)]
use techomato_engine::voucher::{InvoiceItem, Line};
use techomato_store::*;

pub const FROM: &str = "2024-04-01";
pub const TO: &str = "2025-03-31";

pub fn info() -> CompanyInfo {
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
        fy_start: FROM.into(),
        books_from: FROM.into(),
        currency: "INR".into(),
    }
}

pub async fn setup() -> (tempfile::TempDir, Company) {
    let dir = tempfile::tempdir().unwrap();
    let c = Company::create(&dir.path().join("t.tacc"), info())
        .await
        .unwrap();
    (dir, c)
}

pub async fn group(c: &Company, name: &str) -> i64 {
    c.groups()
        .await
        .unwrap()
        .into_iter()
        .find(|g| g.name == name)
        .unwrap()
        .id
}

pub async fn ledger_with(
    c: &Company,
    name: &str,
    group_name: &str,
    extra: serde_json::Value,
) -> i64 {
    let mut v = serde_json::json!({ "id": null, "name": name, "group_id": group(c, group_name).await, "tax_type": null });
    for (k, x) in extra.as_object().unwrap() {
        v[k] = x.clone();
    }
    c.save_ledger(serde_json::from_value(v).unwrap())
        .await
        .unwrap()
}

pub async fn cash(c: &Company) -> i64 {
    c.ledgers()
        .await
        .unwrap()
        .into_iter()
        .find(|l| l.name == "Cash")
        .unwrap()
        .id
}

pub async fn vtype(c: &Company, name: &str) -> i64 {
    c.voucher_types()
        .await
        .unwrap()
        .into_iter()
        .find(|t| t.name == name)
        .unwrap()
        .id
}

pub fn plain(type_id: i64, date: &str, lines: &[(i64, i64)]) -> VoucherInput {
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

pub async fn invoice(
    c: &Company,
    kind: &str,
    date: &str,
    party: i64,
    item_ledger: i64,
    taxable: i64,
    rate_bp: u32,
) -> i64 {
    c.save_voucher(VoucherInput {
        invoice: Some(InvoiceInput {
            party_ledger_id: party,
            place_of_supply: String::new(),
            reverse_charge: false,
            supply_kind: "Regular".into(),
            items: vec![InvoiceItem {
                ledger_id: item_ledger,
                taxable,
                rate_bp,
                cess_bp: 0,
            }],
        }),
        ..plain(vtype(c, kind).await, date, &[])
    })
    .await
    .unwrap()
}
