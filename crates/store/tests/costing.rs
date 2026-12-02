mod common;
use common::*;
use techomato_store::*;

#[tokio::test]
async fn cost_centres_allocate_summarise_and_alter() {
    let (_d, c) = setup().await;
    let rent = ledger_with(&c, "Rent", "Indirect Expenses", serde_json::json!({})).await;
    let cap = ledger_with(&c, "Capital", "Capital Account", serde_json::json!({})).await;
    let hq = c.save_cost_centre(None, "Head Office", None).await.unwrap();
    let blr = c
        .save_cost_centre(None, "Bengaluru", Some(hq))
        .await
        .unwrap();
    let del = c.save_cost_centre(None, "Delhi", Some(hq)).await.unwrap();
    assert!(
        c.save_cost_centre(None, "delhi", None).await.is_err(),
        "names are unique, case-insensitively"
    );
    assert!(
        c.save_cost_centre(Some(hq), "Head Office", Some(blr))
            .await
            .is_err(),
        "no loops"
    );

    let jv = vtype(&c, "Journal").await;
    let mut v = plain(jv, "2024-05-01", &[(rent, 10_000), (cap, -10_000)]);
    v.cost = vec![
        CostAlloc {
            line: 0,
            cost_centre_id: blr,
            amount: 6_000,
        },
        CostAlloc {
            line: 0,
            cost_centre_id: del,
            amount: 4_000,
        },
    ];
    let id = c.save_voucher(v.clone()).await.unwrap();
    assert_eq!(c.voucher(id).await.unwrap().cost.len(), 2);

    let rows = c.cost_centre_summary(FROM, TO).await.unwrap();
    let get = |n: &str| rows.iter().find(|r| r.path.ends_with(n)).unwrap();
    assert_eq!((get("Bengaluru").debit, get("Delhi").debit), (6_000, 4_000));
    assert_eq!(
        rows.iter().find(|r| r.path == "Head Office").unwrap().debit,
        10_000,
        "parent rolls up its children"
    );
    assert_eq!(get("Bengaluru").path, "Head Office / Bengaluru");
    let b = c.cost_centre_breakup(hq, FROM, TO).await.unwrap();
    assert_eq!(b, vec![("Rent".to_string(), 10_000, 0)]);

    // wrong total, wrong side, balance-sheet ledger, bad line, unknown centre
    let bad = |f: &dyn Fn(&mut VoucherInput)| {
        let mut x = v.clone();
        f(&mut x);
        x
    };
    assert!(c
        .save_voucher(bad(&|x| x.cost[1].amount = 3_000))
        .await
        .is_err());
    assert!(c
        .save_voucher(bad(&|x| {
            x.cost = vec![CostAlloc {
                line: 0,
                cost_centre_id: blr,
                amount: -10_000,
            }];
        }))
        .await
        .is_err());
    assert!(c
        .save_voucher(bad(&|x| {
            x.cost = vec![CostAlloc {
                line: 1,
                cost_centre_id: blr,
                amount: -10_000,
            }];
        }))
        .await
        .is_err());
    assert!(c.save_voucher(bad(&|x| x.cost[0].line = 9)).await.is_err());
    assert!(c
        .save_voucher(bad(&|x| x.cost[0].cost_centre_id = 999))
        .await
        .is_err());

    // altering replaces allocations; cancelling removes them from the report
    let mut alt = v.clone();
    alt.id = Some(id);
    alt.cost = vec![CostAlloc {
        line: 0,
        cost_centre_id: del,
        amount: 10_000,
    }];
    c.save_voucher(alt).await.unwrap();
    let rows = c.cost_centre_summary(FROM, TO).await.unwrap();
    assert_eq!(
        rows.iter()
            .find(|r| r.path.ends_with("Delhi"))
            .unwrap()
            .debit,
        10_000
    );
    assert_eq!(
        rows.iter()
            .find(|r| r.path.ends_with("Bengaluru"))
            .unwrap()
            .debit,
        0
    );
    assert!(
        c.delete_cost_centre(del).await.is_err(),
        "centres with allocations stay"
    );
    c.cancel_voucher(id, "t").await.unwrap();
    assert_eq!(
        c.cost_centre_summary(FROM, TO)
            .await
            .unwrap()
            .iter()
            .map(|r| r.debit)
            .sum::<i64>(),
        0
    );
    c.delete_cost_centre(blr).await.unwrap();
}

#[tokio::test]
async fn foreign_currency_lines_rates_and_revaluation() {
    let (_d, c) = setup().await;
    let usd = c
        .save_currency(Currency {
            id: None,
            symbol: "usd".into(),
            name: "US Dollar".into(),
            decimals: 2,
        })
        .await
        .unwrap();
    assert!(
        c.save_currency(Currency {
            id: None,
            symbol: "INR".into(),
            name: String::new(),
            decimals: 2
        })
        .await
        .is_err(),
        "base currency"
    );
    assert!(
        c.save_currency(Currency {
            id: None,
            symbol: "USD".into(),
            name: String::new(),
            decimals: 2
        })
        .await
        .is_err(),
        "duplicate"
    );
    let buyer = ledger_with(
        &c,
        "Acme Inc",
        "Sundry Debtors",
        serde_json::json!({ "currency_id": usd }),
    )
    .await;
    let sales = ledger_with(&c, "Export Sales", "Sales Accounts", serde_json::json!({})).await;
    assert!(c.save_ledger(serde_json::from_value(serde_json::json!({"id":null,"name":"X","group_id":group(&c,"Sundry Debtors").await,"tax_type":null,"currency_id":usd,"opening":100})).unwrap()).await.is_err(), "no opening in FC");
    assert!(c.save_ledger(serde_json::from_value(serde_json::json!({"id":null,"name":"Y","group_id":group(&c,"Sundry Debtors").await,"tax_type":null,"currency_id":99})).unwrap()).await.is_err());

    c.save_exchange_rate(ExchangeRate {
        currency_id: usd,
        date: "2024-04-01".into(),
        rate_e4: 830_000,
    })
    .await
    .unwrap();
    c.save_exchange_rate(ExchangeRate {
        currency_id: usd,
        date: "2024-06-01".into(),
        rate_e4: 840_000,
    })
    .await
    .unwrap();
    assert_eq!(c.rate_on(usd, "2024-05-15").await.unwrap(), Some(830_000));
    assert_eq!(c.rate_on(usd, "2024-06-01").await.unwrap(), Some(840_000));
    assert_eq!(c.rate_on(usd, "2024-03-01").await.unwrap(), None);
    assert!(c
        .save_exchange_rate(ExchangeRate {
            currency_id: usd,
            date: "2024-06-02".into(),
            rate_e4: 0
        })
        .await
        .is_err());

    // USD 1,000.00 @ 83.00 = Rs 83,000.00
    let jv = vtype(&c, "Journal").await;
    let mut v = plain(jv, "2024-04-10", &[(buyer, 8_300_000), (sales, -8_300_000)]);
    assert!(
        c.save_voucher(v.clone()).await.is_err(),
        "foreign ledger line needs forex"
    );
    v.forex = vec![LineForex {
        line: 0,
        amount: 100_000,
        rate_e4: 830_000,
    }];
    let id = c.save_voucher(v.clone()).await.unwrap();
    assert_eq!(c.voucher(id).await.unwrap().forex, v.forex);

    let mut wrong = v.clone();
    wrong.forex[0].rate_e4 = 831_000;
    assert!(
        c.save_voucher(wrong).await.is_err(),
        "base amount must equal the conversion"
    );
    let mut side = v.clone();
    side.forex[0].amount = -100_000;
    assert!(c.save_voucher(side).await.is_err());
    let mut stray = v.clone();
    stray.forex.push(LineForex {
        line: 1,
        amount: -100_000,
        rate_e4: 830_000,
    });
    assert!(
        c.save_voucher(stray).await.is_err(),
        "forex on a base-currency ledger"
    );

    // revaluation at the 84.00 rate: 1,000 USD = Rs 84,000 vs book 83,000 -> +1,000
    let r = c.forex_position("2024-06-30").await.unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(
        (
            r[0].fc_balance,
            r[0].book_inr,
            r[0].revalued_inr,
            r[0].difference
        ),
        (100_000, 8_300_000, Some(8_400_000), Some(100_000))
    );
    // before any rate exists nothing is claimed
    let early = c.forex_position("2024-03-31").await.unwrap();
    assert_eq!((early[0].fc_balance, early[0].difference), (0, None));
    // the ledger's currency is frozen once it has entries
    let mut l = c
        .ledgers()
        .await
        .unwrap()
        .into_iter()
        .find(|l| l.id == buyer)
        .unwrap();
    assert_eq!(l.currency_id, Some(usd));
    l.currency_id = None;
    assert!(c.save_ledger(serde_json::from_value(serde_json::json!({"id":buyer,"name":"Acme Inc","group_id":l.group_id,"tax_type":null})).unwrap()).await.is_err());
    // trial balance (book currency) is unaffected
    let tb = c.trial_balance(FROM, TO, None).await.unwrap();
    assert!(!tb.is_empty());
}
