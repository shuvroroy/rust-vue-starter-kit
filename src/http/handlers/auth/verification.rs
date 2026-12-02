use laravel::auth::{EmailVerification, MustVerifyEmail};
use laravel::config::Section;
use laravel::http::{Next, middleware};
use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::config::AuthFeatures;
use crate::http::handlers::dashboard;
use crate::models::{Team, User};

#[middleware]
pub async fn ensure_enabled(
    features: Section<AuthFeatures>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if !features.email_verification {
        laravel::abort!(404);
    }

    Ok(next.run(request).await)
}

#[laravel::auth::page(verification_notice)]
pub async fn show(user: Authenticated<User>) -> Response {
    if user.has_verified_email() {
        return Redirect::intended(dashboard::show, ()).into_response();
    }

    inertia::render("auth/VerifyEmail", props! {}).into_response()
}

pub async fn store(user: Authenticated<User>, verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    if user.has_verified_email() {
        return Ok(Redirect::intended(dashboard::show, ()));
    }

    verification.send_link(&user).await?;

    Ok(Redirect::back().with("status", "verification-link-sent"))
}

#[laravel::auth::page(verify_email)]
pub async fn update(
    features: Section<AuthFeatures>,
    Authenticated(user): Authenticated<User>,
    verification: EmailVerification<User>,
) -> laravel::Result<Redirect> {
    verification.verify().await?;

    if !features.teams {
        return Ok(Redirect::intended(dashboard::show, [("verified", "1")]));
    }
    let team = Team::current_for(&user).await?;
    Ok(Redirect::intended(
        dashboard::team_dashboard,
        [("team", team.slug.as_str()), ("verified", "1")],
    ))
}
