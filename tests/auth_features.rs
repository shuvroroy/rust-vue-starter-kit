use app::models::User;
use laravel::mail;
use laravel::testing::prelude::*;

fn without_registration() -> Application {
    app::testing::configure()
        .with_env("AUTH_REGISTRATION", "false")
        .create()
}

fn without_email_verification() -> Application {
    app::testing::configure()
        .with_env("AUTH_EMAIL_VERIFICATION", "false")
        .create()
}

fn without_password_confirmation() -> Application {
    app::testing::configure()
        .with_env("AUTH_PASSWORD_CONFIRMATION", "false")
        .create()
}

#[laravel::test(app = without_registration)]
async fn closed_registration_keeps_login_and_password_recovery_available(app: Application) {
    app.get("/register").await.assert_not_found();
    app.post("/register").await.assert_not_found();
    app.get("/").await.assert_inertia().equals("canRegister", false);
    app.get("/login").await.assert_inertia().equals("canRegister", false);
    app.get("/forgot-password").await.assert_ok();
}

#[laravel::test(app = without_email_verification)]
async fn new_accounts_can_use_the_application_without_a_verification_link(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let registered = app
        .post("/register")
        .form([
            ("name", "Taylor"),
            ("email", "taylor@example.com"),
            ("password", "secret-password"),
            ("password_confirmation", "secret-password"),
        ])
        .await;
    mail.assert_nothing_sent();

    let user = User::query()
        .filter(User::email.eq("taylor@example.com"))
        .first_or_fail()
        .await?;
    let team = app::models::Team::find_or_fail(user.current_team_id.unwrap()).await?;
    let dashboard = format!("/{}/dashboard", team.slug);
    registered.assert_redirect_to(&dashboard).assert_authenticated();
    app.get("/dashboard")
        .with_cookies_from(&registered)
        .await
        .assert_redirect_to(&dashboard);
    app.get(&dashboard).with_cookies_from(&registered).await.assert_ok();
    app.get("/settings/teams")
        .with_cookies_from(&registered)
        .await
        .assert_ok();
    app.get("/settings/profile")
        .with_cookies_from(&registered)
        .await
        .assert_inertia()
        .equals("mustVerifyEmail", false);
    app.get("/settings/appearance")
        .with_cookies_from(&registered)
        .await
        .assert_ok();
    app.get("/settings/security")
        .with_cookies_from(&registered)
        .await
        .assert_redirect_to("/user/confirm-password");
    app.get("/email/verify").await.assert_not_found();
    app.post("/email/verification-notification")
        .with_cookies_from(&registered)
        .await
        .assert_not_found();
    app.get("/email/verify/123/placeholder")
        .with_cookies_from(&registered)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = without_password_confirmation)]
async fn skipping_recent_confirmation_still_protects_password_changes(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.get("/settings/security")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("settings/Security");
    app.get("/user/confirm-password")
        .acting_as(&user)
        .await
        .assert_not_found();
    app.post("/user/confirm-password")
        .acting_as(&user)
        .await
        .assert_not_found();
    app.put("/settings/password")
        .acting_as(&user)
        .form([
            ("current_password", "incorrect"),
            ("password", "new-password"),
            ("password_confirmation", "new-password"),
        ])
        .await
        .assert_invalid(&["current_password"]);

    let unverified = User::factory().unverified().create().await?;
    app.get("/settings/security")
        .acting_as(&unverified)
        .await
        .assert_redirect_to("/email/verify");
    Ok(())
}
