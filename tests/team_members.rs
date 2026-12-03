use app::http::handlers::teams::invitations::{TeamInvitationEmail, prune_expired};
use app::models::{Team, TeamInvitation, TeamMember, TeamRole, User};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

#[laravel::test(app = app::testing::with_teams)]
async fn invitations_are_emailed_and_only_the_recipient_can_join(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let owner = User::factory().create().await?;
    let recipient = User::factory()
        .state(|user, _| user.email("Designer@Example.COM"))
        .create()
        .await?;
    let team = Team::create_and_switch(&owner, "Design").await?;
    let personal = Team::ensure_personal(&recipient).await?;
    let send = format!("/settings/teams/{}/invitations", team.slug);

    app.post(&send)
        .acting_as(&owner)
        .form([("email", recipient.email.to_uppercase().as_str()), ("role", "admin")])
        .await
        .assert_redirect_to(format!("/settings/teams/{}", team.slug));
    let invitation = TeamInvitation::query()
        .filter(TeamInvitation::team_id.eq(team.id))
        .first_or_fail()
        .await?;
    mail.assert_queued_where::<TeamInvitationEmail>(|mail| {
        mail.has_to("designer@example.com")
            && mail
                .mailable()
                .login_url
                .contains(&format!("/login?invitation={}&signature=", invitation.code))
    });
    app.get(format!("/login?invitation={}", invitation.code))
        .await
        .assert_inertia()
        .equals("teamInvitation.teamName", "Design");
    app.get(format!("/{}/dashboard", personal.slug))
        .acting_as(&recipient)
        .await
        .assert_inertia()
        .has_count("pendingInvitations", 1)
        .equals("pendingInvitations.0.code", &invitation.code)
        .equals("pendingInvitations.0.inviterName", &owner.name);
    app.post(&send)
        .acting_as(&owner)
        .form([("email", recipient.email.as_str()), ("role", "member")])
        .await
        .assert_invalid(&["email"]);
    app.post(&send)
        .acting_as(&owner)
        .form([("email", owner.email.as_str()), ("role", "member")])
        .await
        .assert_invalid(&["email"]);
    mail.assert_queued_times::<TeamInvitationEmail>(1);

    let accept = format!("/invitations/{}/accept", invitation.code);
    app.post(&accept).await.assert_redirect_to("/login");
    app.post(&accept)
        .acting_as(&owner)
        .await
        .assert_invalid(&["invitation"]);
    app.delete(format!("/invitations/{}", invitation.code))
        .acting_as(&owner)
        .await
        .assert_invalid(&["invitation"]);
    app.post(&accept)
        .acting_as(&recipient)
        .await
        .assert_redirect_to(format!("/{}/dashboard", team.slug));
    assert_eq!(team.role(recipient.id).await?, TeamRole::Admin);
    assert_eq!(User::find_or_fail(recipient.id).await?.current_team_id, Some(team.id));
    app.post(&accept)
        .acting_as(&recipient)
        .await
        .assert_invalid(&["invitation"]);
    app.delete(format!("/invitations/{}", invitation.code))
        .acting_as(&recipient)
        .await
        .assert_invalid(&["invitation"]);
    Ok(())
}

#[laravel::test(app = app::testing::with_teams)]
async fn invitation_management_enforces_roles_and_team_scope(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let owner = User::factory().create().await?;
    let admin = User::factory().create().await?;
    let member = User::factory().create().await?;
    let recipient = User::factory().create().await?;
    let team = Team::create_and_switch(&owner, "Engineering").await?;
    let other = Team::create_and_switch(&owner, "Finance").await?;
    create!(TeamMember {
        team_id: team.id,
        user_id: admin.id,
        role: "admin"
    })
    .await?;
    create!(TeamMember {
        team_id: team.id,
        user_id: member.id,
        role: "member"
    })
    .await?;

    let send = format!("/settings/teams/{}/invitations", team.slug);
    let input = [("email", recipient.email.as_str()), ("role", "member")];
    app.post(&send).acting_as(&member).form(input).await.assert_status(403);
    app.post(&send)
        .acting_as(&recipient)
        .form(input)
        .await
        .assert_status(403);
    app.post(&send)
        .acting_as(&admin)
        .form([("email", recipient.email.as_str()), ("role", "owner")])
        .await
        .assert_invalid(&["role"]);
    app.post(&send).acting_as(&admin).form(input).await.assert_redirect();
    let invitation = TeamInvitation::query()
        .filter(TeamInvitation::team_id.eq(team.id))
        .first_or_fail()
        .await?;
    let cancel = format!("{send}/{}", invitation.code);
    app.delete(format!(
        "/settings/teams/{}/invitations/{}",
        other.slug, invitation.code
    ))
    .acting_as(&owner)
    .await
    .assert_not_found();
    app.delete(&cancel).acting_as(&member).await.assert_status(403);
    app.delete(&cancel).acting_as(&admin).await.assert_redirect();
    app.post(format!("/invitations/{}/accept", invitation.code))
        .acting_as(&recipient)
        .await
        .assert_not_found();

    app.post(&send).acting_as(&admin).form(input).await.assert_redirect();
    let invitation = TeamInvitation::query()
        .filter(TeamInvitation::team_id.eq(team.id))
        .first_or_fail()
        .await?;
    app.delete(format!("/invitations/{}", invitation.code))
        .acting_as(&recipient)
        .await
        .assert_redirect();
    assert!(TeamInvitation::find(invitation.id).await?.is_none());
    mail.assert_queued_times::<TeamInvitationEmail>(2);
    Ok(())
}

#[laravel::test(app = app::testing::with_teams)]
async fn expired_invitations_can_be_replaced_and_are_pruned(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let owner = User::factory().create().await?;
    let recipient = User::factory().create().await?;
    let team = Team::create_and_switch(&owner, "Project").await?;
    let send = format!("/settings/teams/{}/invitations", team.slug);
    let input = [("email", recipient.email.as_str()), ("role", "member")];
    app.post(&send).acting_as(&owner).form(input).await.assert_redirect();
    app.post(&send)
        .acting_as(&owner)
        .form([("email", "other@example.com"), ("role", "admin")])
        .await
        .assert_redirect();
    let original = TeamInvitation::query()
        .filter(TeamInvitation::email.eq(&recipient.email))
        .first_or_fail()
        .await?;
    app.travel(4.days());
    app.post(format!("/invitations/{}/accept", original.code))
        .acting_as(&recipient)
        .await
        .assert_invalid(&["invitation"]);
    app.post(&send).acting_as(&owner).form(input).await.assert_redirect();
    assert!(TeamInvitation::find(original.id).await?.is_none());
    prune_expired().await?;
    assert_eq!(
        TeamInvitation::query()
            .filter(TeamInvitation::team_id.eq(team.id))
            .count()
            .await?,
        1
    );
    Ok(())
}

#[laravel::test(app = app::testing::with_teams)]
async fn owners_manage_members_and_members_can_leave_a_shared_team(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let admin = User::factory().create().await?;
    let member = User::factory().create().await?;
    let personal = Team::ensure_personal(&member).await?;
    let team = Team::create_and_switch(&owner, "Product").await?;
    create!(TeamMember {
        team_id: team.id,
        user_id: member.id,
        role: "member"
    })
    .await?;
    create!(TeamMember {
        team_id: team.id,
        user_id: admin.id,
        role: "admin"
    })
    .await?;
    team.switch_to(member.id).await?;
    let base = format!("/settings/teams/{}", team.slug);
    let target = format!("{base}/members/{}", member.id);
    app.delete(format!("{base}/members/{}", u64::MAX))
        .acting_as(&owner)
        .await
        .assert_not_found();
    app.patch(&target)
        .acting_as(&admin)
        .form([("role", "admin")])
        .await
        .assert_status(403);
    app.delete(&target).acting_as(&admin).await.assert_status(403);
    app.patch(&target)
        .acting_as(&owner)
        .form([("role", "owner")])
        .await
        .assert_invalid(&["role"]);
    app.patch(&target)
        .acting_as(&owner)
        .form([("role", "admin")])
        .await
        .assert_redirect_to(&base);
    assert_eq!(team.role(member.id).await?, TeamRole::Admin);
    let owner_path = format!("{base}/members/{}", owner.id);
    app.delete(&owner_path).acting_as(&owner).await.assert_status(403);
    app.patch(&owner_path)
        .acting_as(&owner)
        .form([("role", "member")])
        .await
        .assert_status(403);
    app.delete(format!("{base}/leave"))
        .acting_as(&owner)
        .await
        .assert_status(403);
    app.delete(&target).acting_as(&owner).await.assert_redirect_to(&base);
    assert_eq!(User::find_or_fail(member.id).await?.current_team_id, Some(personal.id));
    app.get(&base).acting_as(&member).await.assert_status(403);
    app.delete(format!("{base}/leave"))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/settings/teams");
    app.get(&base).acting_as(&admin).await.assert_status(403);
    Ok(())
}

#[laravel::test(app = app::testing::with_teams)]
async fn only_invitation_managers_see_recipient_codes_in_team_settings(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let admin = User::factory().create().await?;
    let member = User::factory().create().await?;
    let team = Team::create_and_switch(&owner, "Support").await?;
    create!(TeamMember {
        team_id: team.id,
        user_id: admin.id,
        role: "admin"
    })
    .await?;
    create!(TeamMember {
        team_id: team.id,
        user_id: member.id,
        role: "member"
    })
    .await?;
    let invitation = create!(TeamInvitation {
        team_id: team.id,
        code: laravel::str::random(64),
        invited_by: owner.id,
        email: "future@example.com",
        role: "member",
    })
    .await?;
    let url = format!("/settings/teams/{}", team.slug);
    for manager in [&owner, &admin] {
        app.get(&url)
            .acting_as(manager)
            .await
            .assert_inertia()
            .equals("invitations.0.code", &invitation.code);
    }
    app.get(&url)
        .acting_as(&member)
        .await
        .assert_inertia()
        .has_count("invitations", 0);
    Ok(())
}
