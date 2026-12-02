use laravel::auth::{Auth, EmailVerification};
use laravel::config::Section;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::config::AuthFeatures;
use crate::http::handlers::dashboard;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Registration {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

pub async fn create() -> Page {
    inertia::render("auth/Register", props! { passwordRules => super::password_rules() })
}

pub async fn store(
    features: Section<AuthFeatures>,
    auth: Auth<User>,
    verification: EmailVerification<User>,
    Valid(form): Valid<Registration>,
) -> laravel::Result<Redirect> {
    let user = match create!(User {
        name: &form.name,
        email: &form.email,
        password: &form.password,
    })
    .await
    {
        Err(error) if laravel::db::is_unique_violation(&error) => {
            invalid!(email => "The email has already been taken.");
        }
        result => result?,
    };

    auth.login(&user).await?;
    if features.email_verification {
        verification.send_link(&user).await?;
    }

    Ok(Redirect::intended(dashboard::show, ()))
}
