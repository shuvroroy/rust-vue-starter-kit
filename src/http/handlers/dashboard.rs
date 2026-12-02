use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::config::AuthFeatures;
use crate::http::handlers::teams::invitations;
use crate::http::middleware::HandleInertiaRequests;
use crate::models::{Team, User};

#[laravel::query]
pub struct DashboardQuery {
    verified: Option<u8>,
}

#[laravel::auth::page(home)]
pub async fn show(
    features: Section<AuthFeatures>,
    Authenticated(user): Authenticated<User>,
    Query(query): Query<DashboardQuery>,
) -> laravel::Result<Response> {
    if !features.teams {
        return Ok(inertia::render("Dashboard", props! {}).into_response());
    }
    let team = Team::current_for(&user).await?;
    let redirect = redirect!(team_dashboard, &team.slug);
    let redirect = match query.verified {
        Some(1) => redirect.with_query([("verified", 1)]),
        _ => redirect,
    };
    Ok(redirect.into_response())
}

pub async fn team_dashboard(Authenticated(mut user): Authenticated<User>, team: Team) -> laravel::Result<Page> {
    let mut props = props! {};
    if user.current_team_id == Some(team.id) {
        team.role(user.id).await?;
    } else {
        team.switch_to(user.id).await?;
        // Inertia collected the shared props before this visit selected a different team.
        user.current_team_id = Some(team.id);
        props.extend(HandleInertiaRequests::account_props(Some(user.clone())).await?);
    }
    props.insert("pendingInvitations", invitations::pending_for_user(&user).await?);
    Ok(inertia::render("Dashboard", props))
}
