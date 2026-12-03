use laravel::db;
use laravel::prelude::*;
use serde::Deserialize;

use crate::models::{Team, TeamMember, TeamRole, User};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateMember {
    #[validate(required, one_of("admin", "member"))]
    role: String,
}

#[derive(Deserialize)]
pub struct MemberParams {
    user: u64,
}

pub async fn update(
    Authenticated(actor): Authenticated<User>,
    team: Team,
    Params(member): Params<MemberParams>,
    Valid(form): Valid<UpdateMember>,
) -> laravel::Result<Redirect> {
    db::transaction_with_attempts(3, async |_| {
        let team = team.locked().await?;
        let mut membership = manageable_member(&team, actor.id, member.user).await?;
        membership.update().role(&form.role).await?;
        Ok(())
    })
    .await?;

    super::success("Member role updated.")?;
    Ok(redirect!(super::edit, &team.slug))
}

pub async fn destroy(
    Authenticated(actor): Authenticated<User>,
    team: Team,
    Params(member): Params<MemberParams>,
) -> laravel::Result<Redirect> {
    db::transaction_with_attempts(3, async |_| {
        let team = team.locked().await?;
        manageable_member(&team, actor.id, member.user).await?;
        Team::detach_member(team.id, member.user, true).await?;
        Ok(())
    })
    .await?;

    super::success("Member removed.")?;
    Ok(redirect!(super::edit, &team.slug))
}

async fn manageable_member(team: &Team, actor: u64, member: u64) -> laravel::Result<TeamMember> {
    if team.role(actor).await? != TeamRole::Owner {
        laravel::abort!(403);
    }
    // PostgreSQL and SQLite store these IDs in signed 64-bit columns.
    if member > i64::MAX as u64 {
        laravel::abort!(404);
    }
    let membership = TeamMember::query()
        .filter(TeamMember::team_id.eq(team.id) & TeamMember::user_id.eq(member))
        .first_or_fail()
        .await?;
    if membership.role == "owner" {
        laravel::abort!(403, "The team owner cannot be changed or removed.");
    }
    Ok(membership)
}

pub async fn leave(Authenticated(user): Authenticated<User>, team: Team) -> laravel::Result<Redirect> {
    db::transaction_with_attempts(3, async |_| {
        let team = team.locked().await?;
        if team.is_personal || team.role(user.id).await? == TeamRole::Owner {
            laravel::abort!(403);
        }
        Team::detach_member(team.id, user.id, false).await?;
        Ok(())
    })
    .await?;
    super::success(&format!("You left the team \"{}\".", team.name))?;
    Ok(redirect!(super::index))
}
