use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn settings_require_login_and_sensitive_settings_require_a_verified_email(
    app: Application,
) -> laravel::Result<()> {
    for path in [
        "/settings",
        "/settings/profile",
        "/settings/security",
        "/settings/appearance",
    ] {
        app.get(path).await.assert_redirect_to("/login");
    }

    let user = User::factory().unverified().create().await?;
    app.get("/settings")
        .acting_as(&user)
        .await
        .assert_redirect_to("/settings/profile");
    app.get("/settings/profile")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("settings/Profile")
        .equals("mustVerifyEmail", true);
    app.get("/settings/security")
        .acting_as(&user)
        .await
        .assert_redirect_to("/email/verify");
    app.get("/settings/appearance")
        .acting_as(&user)
        .await
        .assert_redirect_to("/email/verify");
    app.delete("/settings/profile")
        .acting_as(&user)
        .form([("password", "password")])
        .await
        .assert_redirect_to("/email/verify");
    app.put("/settings/password")
        .acting_as(&user)
        .await
        .assert_redirect_to("/email/verify");
    app.assert_model_exists(&user).await;
    Ok(())
}

#[laravel::test]
async fn changing_the_profile_email_clears_verification_and_displays_a_toast(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let session = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;
    let response = app
        .patch("/settings/profile")
        .with_cookies_from(&session)
        .form([("name", "Taylor"), ("email", "Taylor@Example.com")])
        .await;
    response.assert_valid(&[]).assert_redirect_to("/settings/profile");

    let updated = User::find_or_fail(user.id).await?;
    assert_eq!(updated.name, "Taylor");
    assert_eq!(updated.email, "taylor@example.com");
    assert!(updated.email_verified_at.is_none());
    app.get("/settings/profile")
        .with_cookies_from(&response)
        .await
        .assert_inertia()
        .equals("auth.user.email", "taylor@example.com")
        .flash("toast", json!({"type": "success", "message": "Profile updated."}));
    Ok(())
}

#[laravel::test]
async fn updating_a_name_keeps_the_verified_email(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "unchanged@example.com" }).await?;
    app.patch("/settings/profile")
        .acting_as(&user)
        .form([("name", "New Name"), ("email", "Unchanged@Example.com")])
        .await
        .assert_valid(&[])
        .assert_redirect_to("/settings/profile");

    let updated = User::find_or_fail(user.id).await?;
    assert_eq!(updated.name, "New Name");
    assert_eq!(updated.email_verified_at, user.email_verified_at);
    Ok(())
}

#[laravel::test]
async fn profile_rejects_another_users_email_regardless_of_case(app: Application) -> laravel::Result<()> {
    let _other = create!(User::factory() { email: "taken@example.com" }).await?;
    let user = User::factory().create().await?;
    app.patch("/settings/profile")
        .acting_as(&user)
        .from("/settings/profile")
        .form([("name", "New Name"), ("email", "Taken@Example.com")])
        .await
        .assert_invalid(&["email"])
        .assert_redirect_to("/settings/profile");
    assert_eq!(User::find_or_fail(user.id).await?.email, user.email);
    Ok(())
}

#[laravel::test]
async fn deleting_an_account_requires_its_password_and_ends_the_session(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.delete("/settings/profile")
        .acting_as(&user)
        .from("/settings/profile")
        .form([("password", "incorrect")])
        .await
        .assert_redirect_to("/settings/profile")
        .assert_invalid(&["password"]);
    app.assert_model_exists(&user).await;

    let session = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;
    let response = app
        .delete("/settings/profile")
        .with_cookies_from(&session)
        .form([("password", "password")])
        .await;
    response.assert_redirect_to("/").assert_guest();
    app.assert_model_missing(&user).await;
    Ok(())
}

#[laravel::test]
async fn verified_users_can_open_appearance_settings(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.get("/settings/appearance")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("settings/Appearance");
    Ok(())
}

#[laravel::test]
async fn a_user_can_change_their_password_and_stay_logged_in(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let session = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;
    let response = app
        .put("/settings/password")
        .with_cookies_from(&session)
        .form([
            ("current_password", "password"),
            ("password", "new-password"),
            ("password_confirmation", "new-password"),
        ])
        .await;
    response
        .assert_valid(&[])
        .assert_redirect_to("/settings/security")
        .assert_authenticated_as(&user);
    app.get("/settings/profile")
        .with_cookies_from(&response)
        .await
        .assert_ok();
    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "new-password")])
        .await
        .assert_authenticated_as(&user);
    Ok(())
}

#[laravel::test]
async fn changing_a_password_rejects_wrong_current_password_and_mismatched_confirmation(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.put("/settings/password")
        .acting_as(&user)
        .from("/settings/security")
        .form([
            ("current_password", "incorrect"),
            ("password", "new-password"),
            ("password_confirmation", "mismatch"),
        ])
        .await
        .assert_redirect_to("/settings/security")
        .assert_invalid(&["current_password", "password"]);
    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_authenticated_as(&user);
    Ok(())
}
