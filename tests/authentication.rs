use app::models::{Team, User};
use laravel::auth::{ResetPasswordEmail, VerificationEmail};
use laravel::mail;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

#[laravel::test]
async fn guests_can_open_auth_forms_and_signed_in_users_go_to_the_dashboard(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    for (path, component) in [
        ("/login", "auth/Login"),
        ("/register", "auth/Register"),
        ("/forgot-password", "auth/ForgotPassword"),
    ] {
        app.get(path).await.assert_ok().assert_inertia().component(component);
        app.get(path).acting_as(&user).await.assert_redirect_to("/dashboard");
    }
    app.get("/user/confirm-password").await.assert_redirect_to("/login");
    app.get("/email/verify").await.assert_redirect_to("/login");
    Ok(())
}

#[laravel::test]
async fn registration_signs_in_the_user_and_emails_a_verification_link(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let response = app
        .post("/register")
        .form([
            ("name", "Taylor"),
            ("email", "Taylor@example.com"),
            ("password", "secret-password"),
            ("password_confirmation", "secret-password"),
        ])
        .await;
    let user = User::query()
        .filter(User::email.eq("taylor@example.com"))
        .first_or_fail()
        .await?;
    let team = Team::find_or_fail(user.current_team_id.unwrap()).await?;
    assert!(team.is_personal);
    response
        .assert_redirect_to(format!("/{}/dashboard", team.slug))
        .assert_authenticated_as(&user);
    app.get("/dashboard")
        .with_cookies_from(&response)
        .await
        .assert_redirect_to("/email/verify");

    assert!(user.email_verified_at.is_none());
    mail.assert_queued_where::<VerificationEmail>(|message| message.has_to(&user.email));
    Ok(())
}

#[laravel::test]
async fn registration_reports_duplicate_emails_and_mismatched_passwords(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.post("/register")
        .from("/register")
        .form([
            ("name", "Another user"),
            ("email", user.email.to_uppercase().as_str()),
            ("password", "password"),
            ("password_confirmation", "mismatch"),
        ])
        .await
        .assert_redirect_to("/register")
        .assert_invalid(&["email", "password"])
        .assert_guest();
    Ok(())
}

#[laravel::test]
async fn users_can_log_in_with_remember_me_and_log_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let protected = app.get("/settings/profile").await;
    protected.assert_redirect_to("/login");
    let login = app
        .post("/login")
        .with_cookies_from(&protected)
        .form([
            ("email", user.email.to_uppercase().as_str()),
            ("password", "password"),
            ("remember", "on"),
        ])
        .await;
    login
        .assert_redirect_to("/settings/profile")
        .assert_authenticated_as(&user);
    assert!(User::find_or_fail(user.id).await?.remember_token.is_some());

    let logout = app.post("/logout").with_cookies_from(&login).await;
    logout.assert_redirect_to("/").assert_guest();
    app.get("/dashboard")
        .with_cookies_from(&logout)
        .await
        .assert_redirect_to("/login");
    Ok(())
}

#[laravel::test]
async fn invalid_logins_are_throttled_per_email_and_ip(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let credentials = [("email", user.email.as_str()), ("password", "wrong-password")];
    for _ in 0..5 {
        app.post("/login")
            .from("/login")
            .form(credentials)
            .await
            .assert_invalid(&["email"])
            .assert_guest();
    }
    app.post("/login").form(credentials).await.assert_status(429);
    app.post("/login")
        .form([("email", "other@example.com"), ("password", "wrong-password")])
        .await
        .assert_invalid(&["email"]);
    Ok(())
}

#[laravel::test]
async fn users_can_request_and_redeem_a_single_use_reset_link(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;
    app.post("/forgot-password")
        .from("/forgot-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect_to("/forgot-password");
    mail.assert_queued_where::<ResetPasswordEmail>(|message| message.has_to(&user.email));
    let messages = mail.queued::<ResetPasswordEmail>();
    let link = messages[0].mailable();
    app.get(&link.url)
        .await
        .assert_inertia()
        .component("auth/ResetPassword")
        .equals("email", &user.email)
        .equals("token", &link.token);

    let reset = [
        ("token", link.token.as_str()),
        ("email", user.email.as_str()),
        ("password", "changed-password"),
        ("password_confirmation", "changed-password"),
    ];
    app.post("/reset-password")
        .form(reset)
        .await
        .assert_redirect_to("/login");
    app.post("/reset-password").form(reset).await.assert_invalid(&["email"]);
    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "changed-password")])
        .await
        .assert_authenticated_as(&user);
    Ok(())
}

#[laravel::test]
async fn email_verification_requires_the_signed_in_owner_and_handles_resends(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().unverified().create().await?;
    let other = User::factory().create().await?;

    app.get("/email/verify")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("auth/VerifyEmail");
    app.post("/email/verification-notification")
        .acting_as(&user)
        .from("/email/verify")
        .await
        .assert_redirect_to("/email/verify")
        .assert_session_has("status", "verification-link-sent");
    let messages = mail.queued::<VerificationEmail>();
    let link = &messages[0].mailable().url;
    app.get(link).acting_as(&other).await.assert_status(403);
    assert!(User::find_or_fail(user.id).await?.email_verified_at.is_none());

    let personal = Team::ensure_personal(&user).await?;
    app.get(link)
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/{}/dashboard?verified=1", personal.slug));
    let verified = User::find_or_fail(user.id).await?;
    assert!(verified.email_verified_at.is_some());
    app.post("/email/verification-notification")
        .acting_as(&verified)
        .await
        .assert_redirect_to("/dashboard");
    mail.assert_queued_times::<VerificationEmail>(1);
    Ok(())
}

#[laravel::test]
async fn security_settings_require_recent_password_confirmation(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.get("/settings/security")
        .acting_as(&user)
        .header("Accept", "application/json")
        .await
        .assert_status(423);
    let login = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;
    let intended = "/settings/security?from=profile";
    let protected = app.get(intended).with_cookies_from(&login).await;
    protected.assert_redirect_to("/user/confirm-password");
    app.get("/user/confirm-password")
        .with_cookies_from(&protected)
        .await
        .assert_inertia()
        .component("auth/ConfirmPassword");
    let invalid = app
        .post("/user/confirm-password")
        .with_cookies_from(&protected)
        .form([("password", "incorrect")])
        .await;
    invalid.assert_invalid(&["password"]);
    let confirmed = app
        .post("/user/confirm-password")
        .with_cookies_from(&invalid)
        .form([("password", "password")])
        .await;
    confirmed.assert_redirect_to(intended);
    app.get(intended)
        .with_cookies_from(&confirmed)
        .await
        .assert_inertia()
        .component("settings/Security")
        .has("passwordRules");

    let confirmed_at = laravel::now().timestamp();
    app.travel(3.hours());
    app.get("/settings/security")
        .acting_as(&user)
        .with_session(json!({"auth": {"password_confirmed_at": confirmed_at}}))
        .await
        .assert_redirect_to("/user/confirm-password");
    Ok(())
}

#[laravel::test]
async fn password_confirmation_is_throttled(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    for _ in 0..6 {
        app.post("/user/confirm-password")
            .acting_as(&user)
            .form([("password", "incorrect")])
            .await
            .assert_invalid(&["password"]);
    }
    app.post("/user/confirm-password")
        .acting_as(&user)
        .form([("password", "password")])
        .await
        .assert_status(429);
    Ok(())
}
