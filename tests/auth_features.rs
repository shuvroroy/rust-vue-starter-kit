use app::http::handlers::teams::invitations::TeamInvitationEmail;
use app::models::{Team, TeamInvitation, TeamRole, User};
use laravel::auth::VerificationEmail;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

fn without_registration() -> Application {
    app::testing::configure()
        .with_env("AUTH_REGISTRATION", "false")
        .create()
}

fn invitation_only() -> Application {
    app::testing::configure()
        .with_envs([("AUTH_REGISTRATION", "false"), ("AUTH_TEAMS", "true")])
        .create()
}

fn without_email_verification() -> Application {
    app::testing::configure()
        .with_env("AUTH_EMAIL_VERIFICATION", "false")
        .with_env("AUTH_TEAMS", "true")
        .create()
}

fn without_password_confirmation() -> Application {
    app::testing::configure()
        .with_env("AUTH_PASSWORD_CONFIRMATION", "false")
        .create()
}

#[laravel::test(app = without_registration)]
async fn closed_registration_keeps_login_and_password_recovery_available(app: Application) -> laravel::Result<()> {
    app.get("/register").await.assert_not_found();
    app.post("/register").await.assert_not_found();
    app.get("/").await.assert_inertia().equals("canRegister", false);
    app.get("/login").await.assert_inertia().equals("canRegister", false);
    app.get("/forgot-password").await.assert_ok();

    let owner = User::factory().create().await?;
    let team = Team::create_and_switch(&owner, "Existing team").await?;
    let invitation = create!(TeamInvitation {
        team_id: team.id,
        code: laravel::str::random(64),
        invited_by: owner.id,
        email: "invited@example.com",
        role: "member",
    })
    .await?;
    let register = format!("/register?invitation={}", invitation.code);
    app.get(format!("/login?invitation={}", invitation.code))
        .await
        .assert_inertia()
        .equals("teamInvitation", serde_json::Value::Null);
    app.get(&register).await.assert_not_found();
    app.post(&register).await.assert_not_found();
    Ok(())
}

#[laravel::test(app = invitation_only)]
async fn invited_guests_can_register_once_with_the_invited_address(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let owner = User::factory().create().await?;
    let team = Team::create_and_switch(&owner, "Design").await?;
    app.post(format!("/settings/teams/{}/invitations", team.slug))
        .acting_as(&owner)
        .form([("email", "designer@example.com"), ("role", "admin")])
        .await
        .assert_redirect();
    let invitation = TeamInvitation::query().first_or_fail().await?;
    let register = format!("/register?invitation={}", invitation.code);
    app.get("/login").await.assert_inertia().equals("canRegister", false);
    app.get(format!("/login?invitation={}", invitation.code))
        .await
        .assert_inertia()
        .equals("canRegister", false)
        .equals("teamInvitation.code", &invitation.code);
    app.get(&register).await.assert_not_found();
    let message = mail.queued::<TeamInvitationEmail>();
    let link = &message[0].mailable().login_url;
    let tampered = app.get(format!("{link}x")).await;
    tampered.assert_inertia().equals("canRegister", false);
    app.post(&register)
        .with_cookies_from(&tampered)
        .await
        .assert_not_found();
    let invited = app.get(link).await;
    invited.assert_inertia().equals("canRegister", true);
    app.get(&register)
        .with_cookies_from(&invited)
        .await
        .assert_inertia()
        .component("auth/Register")
        .equals("teamInvitation.email", "designer@example.com");

    let mut form = [
        ("name", "Designer"),
        ("email", "other@example.com"),
        ("password", "secret-password"),
        ("password_confirmation", "secret-password"),
    ];
    app.post(&register)
        .with_cookies_from(&invited)
        .form(form)
        .await
        .assert_invalid(&["email"])
        .assert_guest();
    app.assert_database_count("users", 1).await;
    form[1].1 = "Designer@Example.com";
    let signup = app.post(&register).with_cookies_from(&invited).form(form).await;
    let user = User::query()
        .filter(User::email.eq(&invitation.email))
        .first_or_fail()
        .await?;
    signup
        .assert_authenticated_as(&user)
        .assert_redirect_to(format!("/{}/dashboard", team.slug));
    assert_eq!(team.role(user.id).await?, TeamRole::Admin);
    assert!(user.email_verified_at.is_none());
    mail.assert_queued_where::<VerificationEmail>(|message| message.has_to(&user.email));
    app.get("/dashboard")
        .with_cookies_from(&signup)
        .await
        .assert_redirect_to("/email/verify");
    app.get(&register).await.assert_not_found();
    app.post(&register).form(form).await.assert_not_found();
    Ok(())
}

#[laravel::test(app = invitation_only)]
async fn closed_sign_up_requires_a_pending_invitation_on_every_request(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let owner = User::factory().create().await?;
    let team = Team::create_and_switch(&owner, "Design").await?;
    let send = format!("/settings/teams/{}/invitations", team.slug);
    let recipient = [("email", "guest@example.com"), ("role", "member")];
    app.post(&send)
        .acting_as(&owner)
        .form(recipient)
        .await
        .assert_redirect();
    let invite = TeamInvitation::query().first_or_fail().await?;
    let opened = app
        .get(&mail.queued::<TeamInvitationEmail>()[0].mailable().login_url)
        .await;
    let register = format!("/register?invitation={}", invite.code);
    let form = [
        ("name", "Guest"),
        ("email", "guest@example.com"),
        ("password", "secret-password"),
        ("password_confirmation", "secret-password"),
    ];
    for url in ["/register", "/register?invitation=unknown"] {
        app.get(url).await.assert_not_found();
        app.post(url).form(form).await.assert_not_found();
    }
    app.get(&register).with_cookies_from(&opened).await.assert_ok();
    app.travel(3.days());
    app.post(&register)
        .with_cookies_from(&opened)
        .form(form)
        .await
        .assert_not_found();
    app.get(&register).with_cookies_from(&opened).await.assert_not_found();
    app.post(&send)
        .acting_as(&owner)
        .form(recipient)
        .await
        .assert_redirect();
    let cancelled = TeamInvitation::query().first_or_fail().await?;
    let cancelled_url = format!("/register?invitation={}", cancelled.code);
    let reopened = app
        .get(&mail.queued::<TeamInvitationEmail>()[1].mailable().login_url)
        .await;
    app.get(&cancelled_url).with_cookies_from(&reopened).await.assert_ok();
    app.delete(format!("{send}/{}", cancelled.code))
        .acting_as(&owner)
        .await
        .assert_redirect();
    app.post(&cancelled_url)
        .with_cookies_from(&reopened)
        .form(form)
        .await
        .assert_not_found();
    app.assert_database_count("users", 1).await;
    Ok(())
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
