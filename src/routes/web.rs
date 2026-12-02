use laravel::auth::{Authenticate, RequireVerifiedEmail};
use laravel::prelude::*;

use crate::config::AuthFeatures;
use crate::http::handlers::{auth, dashboard, settings, welcome};

pub fn routes(route: &mut Router, features: &AuthFeatures) {
    route.get("/", welcome::show);
    let dashboard = route.get("/dashboard", dashboard::show).middleware(Authenticate);
    if features.email_verification {
        dashboard.middleware(RequireVerifiedEmail);
    }

    auth::routes(route, features);
    settings::routes(route, features);

    route.fallback(async || laravel::abort(404));
}
