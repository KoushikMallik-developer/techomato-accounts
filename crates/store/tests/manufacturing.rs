mod common;
use common::*;
use techomato_store::*;

async fn item(c: &Company, name: &str, unit: &str) -> i64 {
    let u = c
        .units()
        .await
        .unwrap()
        .into_iter()
        .find(|u| u.symbol == unit)
        .unwrap()
        .id;
    c.save_stock_item(
        serde_json::from_value(
            serde_json::json!({"id": null, "name": name, "group_id": null, "unit_id": u}),
        )
        .unwrap(),
    )
    .await
    .unwrap()
}

fn line(item_id: i64, qty: i64, rate: i64) -> StockLine {
    StockLine {
        item_id,
        godown_id: 1,
        qty,
        rate,
        ledger_id: None,
        gst_rate_bp: None,
    }
}

#[tokio::test]
async fn production_consumes_components_at_average_cost_and_values_the_finished_goods() {
    let (_d, c) = setup().await;
    let steel = item(&c, "Steel", "Kg").await;
    let paint = item(&c, "Paint", "Kg").await;
    let chair = item(&c, "Chair", "Nos").await;
    let sj = vtype(&c, "Stock Journal").await;
    // 100 kg steel @ 50.00 and 20 kg paint @ 200.00 come into stock.
    c.save_voucher(VoucherInput {
        stock: vec![line(steel, 100_000, 5_000), line(paint, 20_000, 20_000)],
        ..plain(sj, "2024-04-01", &[])
    })
    .await
    .unwrap();
    // One chair = 2 kg steel + 0.5 kg paint.
    c.save_bom(
        chair,
        1_000,
        &[
            BomComponent {
                item_id: steel,
                qty: 2_000,
            },
            BomComponent {
                item_id: paint,
                qty: 500,
            },
        ],
    )
    .await
    .unwrap();

    c.produce(chair, 10_000, "2024-04-10", 1).await.unwrap();
    let rows = c.stock_summary("2024-04-01", "2025-03-31").await.unwrap();
    let get = |n: &str| rows.iter().find(|r| r.name == n).unwrap();
    assert_eq!(
        (get("Steel").closing.qty, get("Steel").closing.value),
        (80_000, 400_000)
    );
    assert_eq!(
        (get("Paint").closing.qty, get("Paint").closing.value),
        (15_000, 300_000)
    );
    // 10 chairs cost 20 kg*50 + 5 kg*200 = 2,000.00
    assert_eq!(
        (get("Chair").closing.qty, get("Chair").closing.value),
        (10_000, 200_000)
    );
    // total stock value is unchanged by production: 5,000 + 4,000 = 9,000.00
    assert_eq!(rows.iter().map(|r| r.closing.value).sum::<i64>(), 900_000);

    // Not enough steel for 100 chairs (needs 200 kg): nothing is posted.
    assert!(c.produce(chair, 100_000, "2024-04-11", 1).await.is_err());
    assert_eq!(
        c.stock_summary("2024-04-01", "2025-03-31")
            .await
            .unwrap()
            .iter()
            .find(|r| r.name == "Chair")
            .unwrap()
            .closing
            .qty,
        10_000
    );
}

#[tokio::test]
async fn bom_validation() {
    let (_d, c) = setup().await;
    let a = item(&c, "A", "Nos").await;
    let b = item(&c, "B", "Nos").await;
    let comp = |i: i64, q: i64| BomComponent { item_id: i, qty: q };
    assert!(c.save_bom(a, 1_000, &[]).await.is_err());
    assert!(c.save_bom(a, 0, &[comp(b, 1_000)]).await.is_err());
    assert!(c.save_bom(a, 1_000, &[comp(a, 1_000)]).await.is_err());
    assert!(c
        .save_bom(a, 1_000, &[comp(b, 1_000), comp(b, 2_000)])
        .await
        .is_err());
    assert!(c.save_bom(a, 1_000, &[comp(b, 0)]).await.is_err());
    c.save_bom(a, 1_000, &[comp(b, 1_000)]).await.unwrap();
    c.save_bom(a, 2_000, &[comp(b, 3_000)]).await.unwrap(); // replaces
    let boms = c.boms().await.unwrap();
    assert_eq!(
        (boms.len(), boms[0].output_qty, boms[0].components.len()),
        (1, 2_000, 1)
    );
    assert!(
        c.produce(b, 1_000, "2024-04-10", 1).await.is_err(),
        "no BOM for B"
    );
    assert!(
        c.produce(a, 1_000, "2024-04-10", 1).await.is_err(),
        "no stock of B"
    );
    c.delete_bom(a).await.unwrap();
    assert!(c.boms().await.unwrap().is_empty());
}
