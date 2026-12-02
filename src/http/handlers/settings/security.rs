use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::auth;
use crate::models::User;

pub async fn edit() -> Page {
    inertia::render("settings/Security", props! { passwordRules => auth::password_rules() })
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePassword {
    #[validate(required, current_password)]
    current_password: Password,
    #[validate(required, password, confirmed)]
    password: Password,
}

pub async fn update(auth: Auth<User>, Valid(form): Valid<UpdatePassword>) -> laravel::Result<Redirect> {
    auth.update_password(&form.password).await?;
    inertia::flash("toast", json!({ "type": "success", "message": "Password updated." }))?;

    Ok(redirect!(edit))
}
