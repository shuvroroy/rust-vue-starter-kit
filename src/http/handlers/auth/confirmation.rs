use laravel::hash::Password;
use laravel::http::{Next, middleware};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::http::handlers::dashboard;

const CONFIRMED_AT: &str = "auth.password_confirmed_at";

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmPassword {
    #[validate(required, current_password)]
    password: Password,
}

pub async fn create() -> Page {
    inertia::render("auth/ConfirmPassword", props! {})
}

pub async fn store(session: Session, Valid(_): Valid<ConfirmPassword>) -> Redirect {
    session.put(CONFIRMED_AT, laravel::now().timestamp());
    Redirect::intended(dashboard::show, ())
}

#[middleware]
pub async fn require(request: Request, next: Next) -> laravel::Result<Response> {
    let session = request.session()?;
    if session
        .get::<Timestamp>(CONFIRMED_AT)
        .is_some_and(|when| when.plus(3.hours()).is_future())
    {
        return Ok(next.run(request).await);
    }

    if request.expects_json() {
        laravel::abort!(423, "Password confirmation required.");
    }

    if let Some(destination) = request.uri().path_and_query() {
        session.put("url.intended", destination.as_str());
    }
    Ok(redirect!(create).into_response())
}
