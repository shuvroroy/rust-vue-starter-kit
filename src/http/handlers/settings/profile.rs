use laravel::auth::Auth;
use laravel::config::Section;
use laravel::db;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::json;

use crate::config::AuthFeatures;
use crate::http::handlers::welcome;
use crate::models::{Team, User};

#[laravel::input(fills = User)]
#[validate(authenticated)]
pub struct UpdateProfile {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email, ignore = user))]
    email: String,
}

pub async fn edit(features: Section<AuthFeatures>) -> Page {
    inertia::render(
        "settings/Profile",
        props! { mustVerifyEmail => features.email_verification },
    )
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdateProfile>,
) -> laravel::Result<Redirect> {
    let changes = if user.email != form.email {
        user.update().fill(&form).email_verified_at(None::<Timestamp>)
    } else {
        user.update().name(&form.name)
    };

    match changes.await {
        Err(error) if db::is_unique_violation(&error) => invalid!(email => "The email has already been taken."),
        result => result?,
    }

    inertia::flash("toast", json!({ "type": "success", "message": "Profile updated." }))?;
    Ok(redirect!(edit))
}

#[laravel::input]
#[validate(authenticated)]
pub struct DeleteProfile {
    #[validate(required, current_password)]
    password: Password,
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    auth: Auth<User>,
    inertia: Inertia,
    _: Valid<DeleteProfile>,
) -> laravel::Result<Redirect> {
    db::transaction_with_attempts(3, async |_| {
        Team::delete_owned_by(user.id).await?;
        user.delete().await?;
        Ok(())
    })
    .await?;
    auth.logout().await?;
    inertia.clear_history();

    Ok(redirect!(welcome::show))
}
