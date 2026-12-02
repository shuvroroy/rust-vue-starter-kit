use laravel::auth::{Authenticate, RequireVerifiedEmail};
use laravel::http::MiddlewareGroup;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::config::AuthFeatures;
use crate::http::handlers::auth;

mod profile;
mod security;

pub fn routes(route: &mut Router, features: &AuthFeatures) {
    route.prefix("/settings").middleware(Authenticate).group(|route| {
        route.redirect("/", "/settings/profile");
        route.get("/profile", profile::edit);
        route.patch("/profile", profile::update);

        let mut verified = MiddlewareGroup::new();
        if features.email_verification {
            verified.append(RequireVerifiedEmail);
        }
        route.middleware(verified).group(|route| {
            route.delete("/profile", profile::destroy);
            let security = route.get("/security", security::edit);
            if features.password_confirmation {
                security.middleware(auth::confirmation::require);
            }
            route
                .put("/password", security::update)
                .middleware(Throttle::per_minute(6).bucket("settings-password"));
            route.inertia("/appearance", "settings/Appearance");
        });
    });
}
