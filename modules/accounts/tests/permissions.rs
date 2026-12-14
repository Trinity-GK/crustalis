//! Admin → Roles, and who may give whom which role (PERM-2 to PERM-6, SUDO-3).

use app::models::{Role, User};
use app::testing::sudo;
use laravel::model::create;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";

async fn admin() -> laravel::Result<User> {
    create!(User::factory().admin().with_two_factor() { password: PASSWORD }).await
}

async fn role(key: &str, permissions: &str) -> laravel::Result<Role> {
    create!(Role {
        key,
        name: key,
        permissions,
    })
    .await
}

async fn lead() -> laravel::Result<User> {
    create!(Role {
        key: "lead",
        name: "Lead",
        permissions: r#"["admin.access","roles.manage","audit.view"]"#,
    })
    .await?;
    create!(Role {
        key: "writer",
        name: "Writer",
        permissions: r#"["admin.access","audit.view"]"#,
    })
    .await?;

    User::factory().role("lead").with_two_factor().create().await
}

fn role_form(key: &str, permissions: &[&str]) -> serde_json::Value {
    json!({ "name": key, "key": key, "permissions": permissions })
}

#[laravel::test]
async fn sudo_3_live_validation_cannot_stand_in_for_the_password(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let target = User::factory().create().await?;

    app.delete(format!("/admin/users/{}", target.id))
        .acting_as(&admin)
        .header("precognition", "true")
        .await
        .assert_no_content()
        .assert_header("precognition-success", "true");
    assert!(User::find(target.id).await?.is_some(), "the handler must not run");

    app.post("/admin/system/backups")
        .acting_as(&admin)
        .header("precognition", "true")
        .await
        .assert_no_content();

    // With a fresh confirmation, live validation on a protected form still works...
    app.put(format!("/admin/users/{}", target.id))
        .acting_as(&admin)
        .with_session(sudo())
        .header("precognition", "true")
        .header("precognition-validate-only", "email")
        .json(json!({ "name": "x", "email": "not-an-email", "role": "user" }))
        .await
        .assert_unprocessable();

    Ok(())
}

#[laravel::test]
async fn perm_4_role_managers_cannot_grant_what_they_lack(app: Application) -> laravel::Result<()> {
    let lead = lead().await?;
    let own = Role::first_where(Role::key.eq("lead")).await?.unwrap();
    let user_role = Role::first_where(Role::key.eq("user")).await?.unwrap();
    let writer = Role::first_where(Role::key.eq("writer")).await?.unwrap();

    // Their own role, and the built-in role every sign-up holds, are off limits...
    for role in [&own, &user_role] {
        app.put(format!("/admin/roles/{}", role.id))
            .acting_as(&lead)
            .with_session(sudo())
            .json(role_form(&role.key, &["admin.access", "system.manage"]))
            .await
            .assert_forbidden();
    }

    // ...and no role gets a permission they don't hold.
    app.put(format!("/admin/roles/{}", writer.id))
        .acting_as(&lead)
        .with_session(sudo())
        .json(role_form("writer", &["admin.access", "system.manage"]))
        .await
        .assert_invalid(&["permissions"]);

    app.post("/admin/roles")
        .acting_as(&lead)
        .with_session(sudo())
        .json(role_form("backdoor", &["system.manage"]))
        .await
        .assert_invalid(&["permissions"]);

    app.post("/admin/roles")
        .acting_as(&lead)
        .with_session(sudo())
        .json(role_form("reader", &["audit.view"]))
        .await
        .assert_redirect();

    assert!(
        Role::first_where(Role::key.eq("user"))
            .await?
            .unwrap()
            .permission_set()
            .is_empty()
    );

    Ok(())
}

#[laravel::test]
async fn perm_5_renaming_a_role_keeps_its_users(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    lead().await?;
    let role = Role::first_where(Role::key.eq("writer")).await?.unwrap();
    let member = User::factory().role("writer").create().await?;

    app.put(format!("/admin/roles/{}", role.id))
        .acting_as(&admin)
        .with_session(sudo())
        .json(role_form("author", &["admin.access", "audit.view"]))
        .await
        .assert_redirect();

    assert_eq!(User::find(member.id).await?.unwrap().role, "author");

    Ok(())
}

/// A removed module's permission stays in the roles that hold it, even when they're edited
/// meanwhile, so adding the module back (or upgrading without it for a while) loses no grants.
#[laravel::test]
async fn perm_6_editing_a_role_keeps_unknown_permissions(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let role = create!(Role {
        key: "support",
        name: "Support",
        permissions: r#"["admin.access","audit.view","gone_module.manage"]"#,
    })
    .await?;

    app.put(format!("/admin/roles/{}", role.id))
        .acting_as(&admin)
        .with_session(sudo())
        .json(role_form("support", &["admin.access"]))
        .await
        .assert_redirect();

    let stored = role.fresh().await?.unwrap().permissions;
    assert!(stored.contains("gone_module.manage"), "{stored}");
    assert!(!stored.contains("audit.view"), "{stored}");

    Ok(())
}

#[laravel::test]
async fn perm_4_the_roles_list_offers_only_editable_roles(app: Application) -> laravel::Result<()> {
    let lead = lead().await?;

    app.get("/admin/roles")
        .acting_as(&lead)
        .await
        .assert_inertia()
        .satisfies("roles", |roles: Vec<serde_json::Value>| {
            let editable = |key: &str| roles.iter().find(|r| r["key"] == key).map(|r| r["canEdit"] == true);
            editable("lead") == Some(false) && editable("user") == Some(false) && editable("writer") == Some(true)
        });

    Ok(())
}

#[laravel::test]
async fn perm_2_nobody_can_grant_more_than_they_have(app: Application) -> laravel::Result<()> {
    role("manager", r#"["admin.access","users.manage"]"#).await?;
    let manager = create!(User::factory().role("manager").with_two_factor() { password: PASSWORD }).await?;
    let admin = admin().await?;

    app.post("/admin/users")
        .acting_as(&manager)
        .with_session(sudo())
        .form([
            ("name", "Sneaky"),
            ("email", "sneaky@example.com"),
            ("role", "admin"),
            ("password", PASSWORD),
            ("password_confirmation", PASSWORD),
        ])
        .await
        .assert_invalid(&["role"]);

    app.put(format!("/admin/users/{}", admin.id))
        .acting_as(&manager)
        .with_session(sudo())
        .form([("name", "Owned"), ("email", admin.email.as_str()), ("role", "user")])
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn perm_2_managers_cannot_take_over_each_other(app: Application) -> laravel::Result<()> {
    role("manager", r#"["admin.access","users.manage"]"#).await?;
    let manager = User::factory().role("manager").with_two_factor().create().await?;
    let colleague = User::factory().role("manager").with_two_factor().create().await?;
    let customer = User::factory().create().await?;

    app.delete(format!("/admin/users/{}/two-factor", colleague.id))
        .acting_as(&manager)
        .with_session(sudo())
        .await
        .assert_forbidden();
    app.put(format!("/admin/users/{}", colleague.id))
        .acting_as(&manager)
        .with_session(sudo())
        .form([("name", "Owned"), ("email", "mine@example.com"), ("role", "manager")])
        .await
        .assert_forbidden();
    assert!(User::find_or_fail(colleague.id).await?.has_two_factor());

    // Users with less power are still theirs to manage.
    app.put(format!("/admin/users/{}", customer.id))
        .acting_as(&manager)
        .with_session(sudo())
        .form([
            ("name", "Renamed"),
            ("email", customer.email.as_str()),
            ("role", "user"),
        ])
        .await
        .assert_redirect();
    assert_eq!(User::find_or_fail(customer.id).await?.name, "Renamed");

    Ok(())
}

#[laravel::test]
async fn perm_3_built_in_and_in_use_roles_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let editor_role = Role::first_where(Role::key.eq("editor")).await?.unwrap();
    let custom = role("support", r#"["admin.access"]"#).await?;
    User::factory().role("support").create().await?;

    for role in [editor_role.id, custom.id] {
        app.delete(format!("/admin/roles/{role}"))
            .acting_as(&admin)
            .with_session(sudo())
            .await
            .assert_forbidden();
    }

    Ok(())
}

#[laravel::test]
async fn role_4_the_roles_list_names_permissions_and_the_sidebar_names_the_role(
    app: Application,
) -> laravel::Result<()> {
    let admin = admin().await?;

    app.get("/admin/roles")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("permissions", |permissions: Vec<serde_json::Value>| {
            permissions
                .iter()
                .any(|p| p["key"] == "users.manage" && p["label"].as_str().is_some_and(|l| !l.is_empty()))
        })
        .equals("auth.role_name", "Admin");

    Ok(())
}
