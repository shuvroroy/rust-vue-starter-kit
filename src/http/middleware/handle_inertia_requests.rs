use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::config::AuthFeatures;
use crate::models::User;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let appearance = request.cookie("appearance");
        let appearance = match appearance.as_deref() {
            Some("dark") => "dark",
            Some("light") => "light",
            _ => "system",
        };
        laravel::view::share("appearance", appearance);

        Ok(props! {
            name => laravel::config().app.name.clone(),
            auth => json!({ "user": user }),
            canRegister => laravel::config().section::<AuthFeatures>().registration,
            sidebarOpen => request.cookie("sidebar_state").is_none_or(|state| state == "true"),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
