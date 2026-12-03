use laravel::auth::{Authenticate, RequireVerifiedEmail};
use laravel::http::MiddlewareGroup;
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::config::AuthFeatures;
use crate::http::handlers::{auth, dashboard, settings, teams, welcome};

pub fn routes(route: &mut Router, features: &AuthFeatures) {
    route.get("/", welcome::show);
    route.middleware(Authenticate).group(|route| {
        if features.teams {
            teams::invitation_response_routes(route);
        }

        let mut verified = MiddlewareGroup::new();
        if features.email_verification {
            verified.append(RequireVerifiedEmail);
        }
        route.middleware(verified).group(|route| {
            route.get("/dashboard", dashboard::show);
            if features.teams {
                route.get("/{team:slug}/dashboard", dashboard::team_dashboard);
                teams::verified_routes(route);
            }
        });
    });

    auth::routes(route, features);
    settings::routes(route, features);

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
