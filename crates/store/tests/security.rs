//! Users, roles and permissions are enforced by the store itself.
mod common;
use common::*;
use techomato_store::*;

fn user(name: &str, role: Role, password: &str) -> UserInput {
    serde_json::from_value(
        serde_json::json!({ "id": null, "username": name, "role": role, "password": password }),
    )
    .unwrap()
}

#[tokio::test]
async fn roles_are_enforced_after_security_is_enabled() {
    let (d, mut c) = setup().await;
    let path = d.path().join("t.tacc");
    assert!(!c.security_enabled());
    let cash = cash(&c).await;
    let rent = ledger_with(&c, "Rent", "Indirect Expenses", serde_json::json!({})).await;
    let pay = vtype(&c, "Payment").await;

    // First user must be an Owner with a decent password; then security is on and they are logged in.
    assert!(c
        .save_user(user("clerk", Role::DataEntry, "password1"))
        .await
        .is_err());
    assert!(c
        .save_user(user("admin", Role::Owner, "short"))
        .await
        .is_err());
    let admin = c
        .save_user(user("admin", Role::Owner, "owner-pass-1"))
        .await
        .unwrap();
    assert!(c.security_enabled());
    c.save_user(user("clerk", Role::DataEntry, "clerk-pass-1"))
        .await
        .unwrap();
    c.save_user(user("viewer", Role::Viewer, "viewer-pass-1"))
        .await
        .unwrap();
    assert!(
        c.save_user(user("Clerk", Role::Viewer, "another-pass"))
            .await
            .is_err(),
        "usernames are unique, case-insensitive"
    );
    // The only owner cannot be demoted or disabled.
    let mut demote = user("admin", Role::Accountant, "");
    demote.id = Some(admin);
    assert!(c.save_user(demote).await.is_err());
    c.close().await;

    // Reopened: nothing works until login.
    let mut c = Company::open(&path).await.unwrap();
    assert!(c.ledgers().await.is_err());
    assert!(c.login("clerk", "wrong-password").await.is_err());
    assert!(c.login("nobody", "whatever-pass").await.is_err());

    // Data entry: can post vouchers and see the Day Book, nothing else.
    c.login("CLERK", "clerk-pass-1").await.unwrap();
    let v = c
        .save_voucher(plain(
            pay,
            "2024-04-05",
            &[(rent, 100_000), (cash, -100_000)],
        ))
        .await
        .unwrap();
    assert!(c.day_book(FROM, TO, None).await.is_ok());
    assert!(c.trial_balance(FROM, TO, None).await.is_err());
    assert!(c.cancel_voucher(v, "x").await.is_err());
    let mut alter = plain(pay, "2024-04-05", &[(rent, 1), (cash, -1)]);
    alter.id = Some(v);
    assert!(c.save_voucher(alter).await.is_err());
    assert!(c.users().await.is_err());
    assert!(c.audit_log(10).await.is_err());
    assert!(c.require(Perm::Restore).is_err());

    // Viewer: reports only.
    c.logout();
    c.login("viewer", "viewer-pass-1").await.unwrap();
    assert!(c.trial_balance(FROM, TO, None).await.is_ok());
    assert!(c
        .save_voucher(plain(pay, "2024-04-06", &[(rent, 1), (cash, -1)]))
        .await
        .is_err());
    assert!(c
        .save_ledger(
            serde_json::from_value(
                serde_json::json!({"id": null, "name": "X", "group_id": 1, "tax_type": null})
            )
            .unwrap()
        )
        .await
        .is_err());

    // Owner sees the audit trail with user names and the failed logins.
    c.logout();
    c.login("admin", "owner-pass-1").await.unwrap();
    let audit = c.audit_log(100).await.unwrap();
    assert!(audit
        .iter()
        .any(|a| a.entity == "voucher" && a.action == "create" && a.username == "clerk"));
    let hist = c.login_history(100).await.unwrap();
    assert!(hist.iter().any(|(_, u, ok)| u == "clerk" && !ok));
    assert_eq!(c.permissions().len(), Perm::ALL.len());
}
