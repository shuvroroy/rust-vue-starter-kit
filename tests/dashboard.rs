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

#[laravel::test(app = app::testing::with_teams)]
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

#[laravel::test]
async fn disabling_teams_restores_the_user_dashboard_and_preserves_memberships(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let team = Team::create_and_switch(&owner, "Existing team").await?;
    app.post("/login")
        .form([("email", owner.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/dashboard");
    app.get("/dashboard")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Dashboard")
        .equals("teamsEnabled", false)
        .equals("currentTeam", serde_json::Value::Null)
        .equals("teams", json!([]))
        .missing("pendingInvitations");
    app.get("/settings/profile").acting_as(&owner).await.assert_ok();
    app.get("/settings/teams").acting_as(&owner).await.assert_not_found();
    app.get(format!("/{}/dashboard", team.slug))
        .acting_as(&owner)
        .await
        .assert_not_found();
    app.post("/settings/teams")
        .acting_as(&owner)
        .form([("name", "Another")])
        .await
        .assert_not_found();
    app.post("/invitations/example/accept")
        .acting_as(&owner)
        .await
        .assert_not_found();
    app.delete("/invitations/example")
        .acting_as(&owner)
        .await
        .assert_not_found();
    assert_eq!(User::find_or_fail(owner.id).await?.current_team_id, Some(team.id));
    app.assert_database_count("teams", 1).await;
    Ok(())
}
