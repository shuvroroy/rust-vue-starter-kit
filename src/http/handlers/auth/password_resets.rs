use laravel::auth::Passwords;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct ResetLinkRequest {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
}

#[laravel::query]
pub struct ResetLink {
    #[default]
    email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ResetPassword {
    #[validate(required)]
    token: String,
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

pub async fn create() -> Page {
    inertia::render("auth/ForgotPassword", props! {})
}

pub async fn store(passwords: Passwords<User>, Valid(form): Valid<ResetLinkRequest>) -> laravel::Result<Redirect> {
    passwords.send_reset_link(&form.email).await?;

    Ok(Redirect::back().with(
        "status",
        "If an account exists for that email, we have sent a password reset link.",
    ))
}

#[laravel::auth::page(reset_password)]
pub async fn edit(Params(token): Params<String>, Query(link): Query<ResetLink>) -> Page {
    inertia::render(
        "auth/ResetPassword",
        props! {
            token,
            email => link.email,
            passwordRules => super::password_rules(),
        },
    )
}

pub async fn update(passwords: Passwords<User>, Valid(form): Valid<ResetPassword>) -> laravel::Result<Redirect> {
    passwords.reset(&form.email, &form.token, &form.password).await?;

    Ok(redirect!(super::sessions::create).with("status", "Your password has been reset."))
}
