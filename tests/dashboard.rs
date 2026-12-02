use app::models::{Team, User};
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_are_redirected_to_login(app: Application) {
    app.get("/dashboard").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn unverified_users_are_redirected_to_verification(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;
    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to("/email/verify");
    Ok(())
}

#[laravel::test]
async fn the_dashboard_shares_the_user_and_sidebar_preference(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let personal = Team::ensure_personal(&user).await?;
    let path = format!("/{}/dashboard", personal.slug);
    app.get("/dashboard").acting_as(&user).await.assert_redirect_to(&path);
    app.get(&path)
        .acting_as(&user)
        .cookie("sidebar_state", "false")
        .await
        .assert_inertia()
        .component("Dashboard")
        .equals("auth.user.email", &user.email)
        .missing("auth.user.password")
        .missing("auth.user.remember_token")
        .equals("sidebarOpen", false)
        .equals("currentTeam.slug", &personal.slug)
        .equals("currentTeam.role", "owner")
        .equals("teams.0.isCurrent", true)
        .equals("pendingInvitations", json!([]));
    Ok(())
}
