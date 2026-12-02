mod common;
use common::*;

#[tokio::test]
async fn custom_voucher_type_numbers_independently_and_builtin_keeps_name() {
    let (_d, c) = setup().await;
    let id = c.save_voucher_type(None, "Cash Payment", "Payment", "CP-", "", 100).await.unwrap();
    let t = c.voucher_types().await.unwrap().into_iter().find(|t| t.id == id).unwrap();
    assert_eq!((t.base_type.as_str(), t.prefix.as_str(), t.next_number), ("Payment", "CP-", 100));

    let cash = cash(&c).await;
    let rent = ledger_with(&c, "Rent", "Indirect Expenses", serde_json::json!({})).await;
    c.save_voucher(plain(id, "2024-07-01", &[(rent, 500), (cash, -500)])).await.unwrap();
    let t = c.voucher_types().await.unwrap().into_iter().find(|t| t.id == id).unwrap();
    assert_eq!(t.next_number, 101);

    assert!(c.save_voucher_type(None, "cash payment", "Payment", "", "", 1).await.is_err(), "duplicate name");
    assert!(c.save_voucher_type(None, "Odd", "Nonsense", "", "", 1).await.is_err(), "unknown base type");

    // the built-in Payment type: numbering changes, the name does not
    let pay = vtype(&c, "Payment").await;
    c.save_voucher_type(Some(pay), "Renamed", "Payment", "P/", "/26", 7).await.unwrap();
    let t = c.voucher_types().await.unwrap().into_iter().find(|t| t.id == pay).unwrap();
    assert_eq!((t.name.as_str(), t.prefix.as_str(), t.next_number), ("Payment", "P/", 7));
}
