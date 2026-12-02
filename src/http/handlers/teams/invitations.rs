use laravel::db::{self, col};
use laravel::mail::{self, Mailable};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::http::handlers::{auth::sessions, dashboard};
use crate::models::{Team, TeamInvitation, TeamMember, User};

#[derive(Mailable)]
#[mail(subject = "You've been invited to join {team_name}")]
pub struct TeamInvitationEmail {
    pub team_name: String,
    pub inviter_name: String,
    pub login_url: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewInvitation {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
    #[validate(required, one_of("admin", "member"))]
    role: String,
}

#[derive(Deserialize)]
pub struct InvitationParams {
    invitation: String,
}

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    team: Team,
    Valid(form): Valid<NewInvitation>,
) -> laravel::Result<Redirect> {
    db::transaction_with_attempts(3, async |_| {
        let team = team.locked().await?;
        can_invite(&team, actor.id).await?;

        let team_id = team.id;
        let email = &form.email;
        let member = db::query!(
            "SELECT m.id FROM team_members m JOIN users u ON u.id = m.user_id
             WHERE m.team_id = {team_id} AND LOWER(u.email) = {email}"
        )
        .select_one_as::<i64>()
        .await?;
        if member.is_some() {
            invalid!(email => "This user is already a member of the team.");
        }

        if let Some(previous) = TeamInvitation::query()
            .filter(
                TeamInvitation::team_id.eq(team.id)
                    & TeamInvitation::email.eq(email)
                    & TeamInvitation::accepted_at.is_null(),
            )
            .first()
            .await?
        {
            if previous.expires_at.is_none_or(|date| date > laravel::now().timestamp()) {
                invalid!(email => "An invitation has already been sent to this email address.");
            }
            previous.delete().await?;
        }

        let code = laravel::str::random(64);
        create!(TeamInvitation {
            team_id: team.id,
            email,
            role: &form.role,
            invited_by: actor.id,
            code: &code,
            expires_at: laravel::now().plus(3.days()),
        })
        .await?;

        mail::to(email.as_str())
            .queue(TeamInvitationEmail {
                team_name: team.name,
                inviter_name: actor.name.clone(),
                login_url: laravel::url::signed_route(sessions::create, [("invitation", code.as_str())])?,
            })
            .await?;
        Ok(())
    })
    .await?;

    super::success("Invitation sent.")?;
    Ok(redirect!(super::edit, &team))
}

async fn can_invite(team: &Team, user_id: i64) -> laravel::Result<()> {
    if !team.role(user_id).await?.can_manage() {
        laravel::abort!(403);
    }
    Ok(())
}

pub async fn destroy(
    Authenticated(actor): Authenticated<User>,
    team: Team,
    Params(params): Params<InvitationParams>,
) -> laravel::Result<Redirect> {
    db::transaction_with_attempts(3, async |_| {
        let team = team.locked().await?;
        can_invite(&team, actor.id).await?;
        let invite = TeamInvitation::query()
            .filter(
                TeamInvitation::team_id.eq(team.id)
                    & TeamInvitation::code.eq(&params.invitation)
                    & TeamInvitation::accepted_at.is_null(),
            )
            .first_or_fail()
            .await?;
        invite.delete().await?;
        Ok(())
    })
    .await?;

    super::success("Invitation cancelled.")?;
    Ok(redirect!(super::edit, &team))
}

pub async fn accept(
    Authenticated(user): Authenticated<User>,
    Params(code): Params<String>,
) -> laravel::Result<Redirect> {
    let team = join(&code, user.id).await?;

    super::success("Invitation accepted.")?;
    Ok(redirect!(dashboard::team_dashboard, &team))
}

pub(crate) async fn join(code: &str, user_id: i64) -> laravel::Result<Team> {
    db::transaction_with_attempts(3, async |_| {
        let (team, mut invite) = for_recipient(code, user_id).await?;
        if !TeamMember::query()
            .filter(TeamMember::team_id.eq(team.id) & TeamMember::user_id.eq(user_id))
            .exists()
            .await?
        {
            create!(TeamMember {
                team_id: team.id,
                user_id,
                role: &invite.role
            })
            .await?;
        }
        invite.update().accepted_at(laravel::now()).await?;
        team.switch_to(user_id).await?;
        Ok(team)
    })
    .await
}

pub async fn decline(
    Authenticated(user): Authenticated<User>,
    Params(code): Params<String>,
) -> laravel::Result<Redirect> {
    let current = db::transaction_with_attempts(3, async |_| {
        let (_, invite) = for_recipient(&code, user.id).await?;
        invite.delete().await?;
        Team::current_for(&user).await
    })
    .await?;

    super::success("Invitation declined.")?;
    Ok(redirect!(dashboard::team_dashboard, &current))
}

async fn for_recipient(code: &str, user_id: i64) -> laravel::Result<(Team, TeamInvitation)> {
    let team_id: i64 = db::table("team_invitations")
        .filter(col("code").eq(code))
        .value("team_id")
        .await?
        .or_abort(404)?;
    let team = Team::find_or_fail(team_id).await?.locked().await?;
    let invite: TeamInvitation = db::table("team_invitations")
        .filter(col("team_id").eq(team_id) & col("code").eq(code))
        .lock_for_update()
        .first()
        .await?
        .or_abort(404)?;
    let email: String = db::table("users")
        .filter(col("id").eq(user_id))
        .lock_for_update()
        .value("email")
        .await?
        .or_abort(404)?;
    if invite.email.to_lowercase() != email.to_lowercase() {
        invalid!(invitation => "This invitation was sent to a different email address.");
    }
    if invite.accepted_at.is_some() {
        invalid!(invitation => "This invitation has already been accepted.");
    }
    if invite.expires_at.is_some_and(|date| date <= laravel::now().timestamp()) {
        invalid!(invitation => "This invitation has expired.");
    }
    Ok((team, invite))
}

#[derive(db::FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvitationContext {
    pub code: String,
    pub email: String,
    team_name: String,
}

impl InvitationContext {
    pub(crate) fn session_key(&self) -> String {
        format!("auth.invited_registration.{}", self.code)
    }
}

pub async fn context(code: Option<&str>) -> laravel::Result<Option<InvitationContext>> {
    let Some(code) = code else { return Ok(None) };
    db::table("team_invitations as i")
        .join("teams as t", col("i.team_id").eq(col("t.id")))
        .filter(col("i.code").eq(code) & col("t.deleted_at").is_null() & pending())
        .select(["i.code", "i.email", "t.name as team_name"])
        .first()
        .await
}

pub async fn pending_for_user(user: &User) -> laravel::Result<Vec<Value>> {
    let invitations = db::table("team_invitations as i")
        .join("teams as t", col("i.team_id").eq(col("t.id")))
        .join("users as u", col("i.invited_by").eq(col("u.id")))
        .filter(col("i.email").eq(user.email.to_lowercase()) & pending())
        .select(["i.code", "u.name", "t.name", "t.slug"])
        .order_by(col("i.id").desc())
        .get::<(String, String, String, String)>()
        .await?;
    Ok(invitations
        .into_iter()
        .map(|(code, inviter, name, slug)| {
            json!({
                "code": code, "inviterName": inviter, "team": {"name": name, "slug": slug}
            })
        })
        .collect())
}

pub async fn pending_for_team(team: &Team) -> laravel::Result<Vec<Value>> {
    let invitations = db::table("team_invitations as i")
        .filter(col("i.team_id").eq(team.id) & pending())
        .select(["i.code", "i.email", "i.role", "i.created_at"])
        .order_by(col("i.id").desc())
        .get::<(String, String, String, laravel::time::Timestamp)>()
        .await?;
    Ok(invitations
        .into_iter()
        .map(|(code, email, role, created_at)| {
            json!({
                "code": code, "email": email, "role": role, "role_label": role.upper_first(), "created_at": created_at
            })
        })
        .collect())
}

fn pending() -> db::Condition {
    col("i.accepted_at").is_null()
        & (col("i.expires_at").is_null() | col("i.expires_at").gt(laravel::now().timestamp()))
}

pub async fn prune_expired() -> laravel::Result<()> {
    TeamInvitation::query()
        .filter(TeamInvitation::expires_at.le(laravel::now().timestamp()))
        .delete()
        .await?;
    Ok(())
}
