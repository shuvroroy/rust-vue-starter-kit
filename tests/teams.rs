use app::models::{Team, TeamMember, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test(app = app::testing::with_teams)]
async fn creating_renaming_and_switching_teams_updates_the_dashboard(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let personal = Team::ensure_personal(&owner).await?;
    app.post("/settings/teams")
        .acting_as(&owner)
        .form([("name", "River Lab")])
        .await
        .assert_redirect_to("/settings/teams/river-lab");
    app.get("/settings/teams/river-lab")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("teams/Edit")
        .equals("permissions.canDeleteTeam", true)
        .equals("members.0.email", &owner.email)
        .equals("members.0.role", "owner");

    app.patch("/settings/teams/river-lab")
        .acting_as(&owner)
        .form([("name", "River Studio")])
        .await
        .assert_redirect_to("/settings/teams/river-studio");
    app.get("/river-lab/dashboard")
        .acting_as(&owner)
        .await
        .assert_not_found();
    app.post(format!("/settings/teams/{}/switch", personal.slug))
        .acting_as(&owner)
        .await
        .assert_redirect_to(format!("/{}/dashboard", personal.slug));
    app.get("/river-studio/dashboard")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Dashboard")
        .equals("currentTeam.slug", "river-studio")
        .equals("currentTeam.isCurrent", true);
    app.get("/dashboard")
        .acting_as(&owner)
        .await
        .assert_redirect_to("/river-studio/dashboard");
    app.get("/settings/teams")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("teams/Index")
        .has("teams");
    Ok(())
}

#[laravel::test(app = app::testing::with_teams)]
async fn invalid_names_and_collisions_do_not_overwrite_other_teams(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let other = User::factory().create().await?;
    app.post("/settings/teams")
        .acting_as(&owner)
        .form([("name", "Settings")])
        .await
        .assert_invalid(&["name"]);
    app.post("/settings/teams")
        .acting_as(&owner)
        .form([("name", "Field Notes")])
        .await
        .assert_redirect_to("/settings/teams/field-notes");
    app.post("/settings/teams")
        .acting_as(&other)
        .form([("name", "Field Notes")])
        .await
        .assert_redirect_to("/settings/teams/field-notes-1");
    app.get("/field-notes/dashboard")
        .acting_as(&other)
        .await
        .assert_status(403);
    app.get("/settings/teams/field-notes")
        .acting_as(&other)
        .await
        .assert_status(403);
    app.post("/settings/teams/field-notes/switch")
        .acting_as(&other)
        .await
        .assert_status(403);
    app.get("/dashboard")
        .acting_as(&other)
        .await
        .assert_redirect_to("/field-notes-1/dashboard");
    Ok(())
}

#[laravel::test(app = app::testing::with_teams)]
async fn deleting_a_team_requires_ownership_and_name_confirmation_and_restores_access(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let member = User::factory().create().await?;
    let personal = Team::ensure_personal(&owner).await?;
    let member_personal = Team::ensure_personal(&member).await?;
    let team = Team::create_and_switch(&owner, "Makers Club").await?;
    create!(TeamMember {
        team_id: team.id,
        user_id: member.id,
        role: "member"
    })
    .await?;
    team.switch_to(member.id).await?;

    let url = "/settings/teams/makers-club";
    app.delete(url)
        .acting_as(&member)
        .form([("name", team.name.as_str())])
        .await
        .assert_status(403);
    app.delete(url)
        .acting_as(&owner)
        .form([("name", "Another team")])
        .await
        .assert_invalid(&["name"]);
    app.delete(format!("/settings/teams/{}", personal.slug))
        .acting_as(&owner)
        .form([("name", personal.name.as_str())])
        .await
        .assert_status(403);
    app.delete(url)
        .acting_as(&owner)
        .form([("name", team.name.as_str())])
        .await
        .assert_redirect_to("/settings/teams");

    app.get("/makers-club/dashboard")
        .acting_as(&member)
        .await
        .assert_not_found();
    assert_eq!(User::find_or_fail(owner.id).await?.current_team_id, Some(personal.id));
    assert_eq!(
        User::find_or_fail(member.id).await?.current_team_id,
        Some(member_personal.id)
    );
    app.assert_database_missing("team_members", json!({"team_id": team.id}))
        .await;
    Ok(())
}

#[laravel::test(app = app::testing::with_teams)]
async fn account_deletion_removes_owned_teams_and_preserves_other_owners_teams(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let member = User::factory().create().await?;
    let personal = Team::ensure_personal(&owner).await?;
    let other_team = Team::ensure_personal(&member).await?;
    let shared = Team::create_and_switch(&owner, "Field Office").await?;
    create!(TeamMember {
        team_id: shared.id,
        user_id: member.id,
        role: "member"
    })
    .await?;
    create!(TeamMember {
        team_id: other_team.id,
        user_id: owner.id,
        role: "member"
    })
    .await?;
    shared.switch_to(member.id).await?;
    app.delete("/settings/profile")
        .acting_as(&owner)
        .form([("password", "password")])
        .await
        .assert_redirect_to("/")
        .assert_guest();
    assert!(Team::find_or_fail(personal.id).await?.deleted_at.is_some());
    assert!(Team::find_or_fail(shared.id).await?.deleted_at.is_some());
    assert_eq!(
        User::find_or_fail(member.id).await?.current_team_id,
        Some(other_team.id)
    );
    app.get(format!("/{}/dashboard", other_team.slug))
        .acting_as(&member)
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test(app = app::testing::with_teams)]
async fn team_management_uses_the_same_authentication_and_verification_gates_as_dashboard(
    app: Application,
) -> laravel::Result<()> {
    app.get("/settings/teams").await.assert_redirect_to("/login");
    let unverified = User::factory().unverified().create().await?;
    app.get("/settings/teams")
        .acting_as(&unverified)
        .await
        .assert_redirect_to("/email/verify");
    app.post("/settings/teams")
        .acting_as(&unverified)
        .form([("name", "Field Lab")])
        .await
        .assert_redirect_to("/email/verify");
    Ok(())
}
