use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;

use crate::http::handlers::{dashboard, welcome};
use crate::models::{Team, User};

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

#[laravel::auth::page(login)]
pub async fn create(Query(query): Query<super::InvitationQuery>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "auth/Login",
        props! {
            canResetPassword => true,
            teamInvitation => query.context().await?,
        },
    ))
}

pub async fn store(auth: Auth<User>, login: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let key = format!("login:{}|{}", login.email, login.request().ip());
    rate_limit::attempt(&key, Limit::per_minute(5)).await??;
    let user = auth
        .attempt(&login.email, &login.password)
        .remember(login.remember)
        .await?;
    rate_limit::clear(&key).await?;

    let team = Team::current_for(&user).await?;
    Ok(Redirect::intended(dashboard::team_dashboard, [("team", team.slug)]))
}

pub async fn destroy(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia.clear_history();

    Ok(redirect!(welcome::show))
}
