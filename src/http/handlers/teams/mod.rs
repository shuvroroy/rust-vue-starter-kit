pub mod invitations;
mod members;

use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;

use crate::models::{Team, TeamRole, User};

pub fn verified_routes(route: &mut Router) {
    route.prefix("/settings/teams").group(|route| {
        route.get("/", index);
        route.post("/", store);
        route.get("/{team:slug}", edit);
        route.patch("/{team:slug}", update);
        route.delete("/{team:slug}", destroy);
        route.post("/{team:slug}/switch", current_team::update);
        route.delete("/{team:slug}/leave", members::leave);
        route.patch("/{team:slug}/members/{user}", members::update);
        route.delete("/{team:slug}/members/{user}", members::destroy);
        route.post("/{team:slug}/invitations", invitations::store);
        route.delete("/{team:slug}/invitations/{invitation}", invitations::destroy);
    });
}

pub fn invitation_response_routes(route: &mut Router) {
    route.post("/invitations/{invitation}/accept", invitations::accept);
    route.delete("/invitations/{invitation}", invitations::decline);
}

#[laravel::input]
#[validate(authenticated)]
pub struct TeamName {
    #[validate(required, max_length(255))]
    name: String,
}

#[derive(db::FromRow, Serialize)]
struct Member {
    id: u64,
    name: String,
    email: String,
    role: String,
    role_label: String,
}

pub async fn index() -> Page {
    inertia::render("teams/Index", props! {})
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<TeamName>,
) -> laravel::Result<Redirect> {
    validate_name(&form.name)?;
    let team = Team::create_and_switch(&user, &form.name).await?;
    success("Team created.")?;
    Ok(redirect!(edit, &team))
}

pub async fn edit(Authenticated(user): Authenticated<User>, team: Team) -> laravel::Result<Page> {
    let role = team.role(user.id).await?;
    let owner = role == TeamRole::Owner;
    let manage = role.can_manage();
    let id = team.id;
    let members = db::query!(
        "SELECT u.id, u.name, u.email, m.role,
                UPPER(SUBSTR(m.role, 1, 1)) || SUBSTR(m.role, 2) AS role_label
         FROM team_members m JOIN users u ON u.id = m.user_id WHERE m.team_id = {id}
         ORDER BY LOWER(u.name), u.id"
    )
    .select_as::<Member>()
    .await?;
    let invitations = if manage {
        invitations::pending_for_team(&team).await?
    } else {
        Vec::new()
    };
    Ok(inertia::render(
        "teams/Edit",
        props! {
            team => json!({"id": team.id, "name": team.name, "slug": team.slug, "isPersonal": team.is_personal}),
            members,
            invitations,
            permissions => json!({
                "canUpdateTeam": manage, "canDeleteTeam": owner && !team.is_personal,
                "canAddMember": owner, "canUpdateMember": owner, "canRemoveMember": owner,
                "canCreateInvitation": manage, "canCancelInvitation": manage
            }),
            availableRoles => json!([{"value":"admin", "label":"Admin"}, {"value":"member", "label":"Member"}])
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    team: Team,
    Valid(form): Valid<TeamName>,
) -> laravel::Result<Redirect> {
    validate_name(&form.name)?;
    let team = team.rename(user.id, &form.name).await?;
    success("Team updated.")?;
    Ok(redirect!(edit, &team))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    team: Team,
    Valid(form): Valid<TeamName>,
) -> laravel::Result<Redirect> {
    db::transaction_with_attempts(3, async |_| {
        let team = team.locked().await?;
        if team.role(user.id).await? != TeamRole::Owner || team.is_personal {
            laravel::abort!(403);
        }
        if form.name != team.name {
            invalid!(name => "The team name does not match.");
        }
        team.remove(user.id).await
    })
    .await?;
    success("Team deleted.")?;
    Ok(redirect!(index))
}

mod current_team {
    use super::*;
    use crate::http::handlers::dashboard;

    pub async fn update(Authenticated(user): Authenticated<User>, team: Team) -> laravel::Result<Redirect> {
        team.switch_to(user.id).await?;
        Ok(redirect!(dashboard::team_dashboard, &team))
    }
}

fn success(message: &str) -> laravel::Result<()> {
    inertia::flash("toast", json!({"type": "success", "message": message}))
}

fn validate_name(name: &str) -> laravel::Result<()> {
    let slug = name.ascii().slug();
    if RESERVED_NAMES.split_ascii_whitespace().any(|reserved| reserved == slug) {
        invalid!(name => "This team name is reserved and cannot be used.");
    }
    Ok(())
}

const RESERVED_NAMES: &str = "
300 302 400 401 402 403 404 405 406 407 408 409 410 411 412 413 414 415 416 417 418 419 420 421 422 423 424
425 426 427 428 429 430 431 500 501 502 503 504 505 506 507 508 509 510 511 693 694 695 900 about account
accounts accounts-payable accounts-receivable accountspayable accountsreceivable admin advisories anonymous
any api app apps attributes auth billing bills blob blog bounty branches build business businesses cache
careers case-studies categories central certification changelog chat cla claim claims cloud code-review
code-reviews codereview collection collections comments commit commits companies compare contact
contributing cookbook copilot coupons customer customer-stories customers dashboard dashboard-feed
dashboards delete deploy design develop developer diff discover discussions downloads downtime editor
editors edu education email enterprise events explore favicon featured features files fixtures
forgot-password forked fraud garage gist gists graphs groups guide guides help help-wanted home hooks
hosting hovercards identity images inbox index individual info integration interfaces introduction
invalid-email-address investors invitations invoice invoices issues jobs join journal journals lab labs
languages launch layouts learn legal library linux listings lists livewire login logos logout mac
maintenance malware man mariadb marketing marketplace mention mentioned mentioning mentions migrating
milestones mine mirrors mobile mysql n8n navigation network network-rules new news none nonprofit nonprofits
notices notifications oauth offer open-source org organisations organizations orgs pages partners pay
payable payments percona personal plans plugins popular popularity postgres postgresql posts press preview
pricing professional projects pulls raw readme receivable recommendations redeem register releases render
reply repositories reset-password resources restore revert review reviews save-net-neutrality saved scraping
search security services sessions settings shareholders shop showcases sign-in sign-up signin signup site
socials spam sponsors ssh staff starred stars start static status statuses storage store stories stripe
styleguide subscriptions suggest suggestion suggestions support suspended suspension talks teach teacher
teachers teaching team teams ten terms timeline topic topics tos tour train training translations tree
trending undefined up update updates upstash user username users visualization watching well-known wiki
wikis windows works-with www www0 www1 www2 www3 www4 www5 www6 www7 www8 www9 zones
";
