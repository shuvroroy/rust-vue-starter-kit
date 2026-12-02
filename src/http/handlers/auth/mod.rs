pub mod confirmation;
mod password_resets;
mod registration;
pub(super) mod sessions;
mod verification;

use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::config::AuthFeatures;
use crate::http::handlers::teams::invitations;

#[laravel::query]
pub struct InvitationQuery {
    invitation: Option<String>,
}

impl InvitationQuery {
    async fn context(&self) -> laravel::Result<Option<invitations::InvitationContext>> {
        if !laravel::config().section::<AuthFeatures>().teams {
            return Ok(None);
        }
        invitations::context(self.invitation.as_deref()).await
    }

    async fn registration_context(
        &self,
        features: &AuthFeatures,
        session: &Session,
    ) -> laravel::Result<Option<invitations::InvitationContext>> {
        let invitation = self
            .context()
            .await?
            .filter(|invite| session.has(&invite.session_key()));
        if invitation.is_none() && !features.registration {
            laravel::abort!(404);
        }
        Ok(invitation)
    }
}

pub fn routes(route: &mut Router, features: &AuthFeatures) {
    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", sessions::create);
        route.post("/login", sessions::store);
        if features.registration || features.teams {
            route.get("/register", registration::create);
            route.post("/register", registration::store);
        }
        route.get("/forgot-password", password_resets::create);
        route
            .post("/forgot-password", password_resets::store)
            .middleware(Throttle::per_minute(6).bucket("password-reset-link"));
        route.get("/reset-password/{token}", password_resets::edit);
        route
            .post("/reset-password", password_resets::update)
            .middleware(Throttle::per_minute(6).bucket("password-reset"));
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", sessions::destroy);
        if features.password_confirmation {
            route.get("/user/confirm-password", confirmation::create);
            route
                .post("/user/confirm-password", confirmation::store)
                .middleware(Throttle::per_minute(6).bucket("password-confirmation"));
        }
    });

    // The framework requires the two marked verification handlers to have routes at boot.
    route
        .middleware((verification::ensure_enabled, Authenticate))
        .group(|route| {
            route.get("/email/verify", verification::show);
            route
                .post("/email/verification-notification", verification::store)
                .middleware(Throttle::per_minute(6).bucket("verification-resend"));
            route
                .get("/email/verify/{id}/{hash}", verification::update)
                .middleware(Throttle::per_minute(6).bucket("verification-verify"));
        });
}

pub fn password_rules() -> &'static str {
    if laravel::config().app.env.is_production() {
        "minlength: 12; required: lower; required: upper; required: digit; required: special;"
    } else {
        "minlength: 8;"
    }
}
