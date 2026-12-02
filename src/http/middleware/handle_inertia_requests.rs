use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::config::AuthFeatures;
use crate::models::{Team, User};

pub struct HandleInertiaRequests;

impl HandleInertiaRequests {
    pub(crate) async fn account_props(mut user: Option<User>) -> laravel::Result<Props> {
        let teams = match user.as_ref() {
            Some(user) if laravel::config().section::<AuthFeatures>().teams => Team::for_user(user).await?,
            _ => Vec::new(),
        };
        let current = teams.iter().find(|team| team.is_current);
        if let Some(account) = &mut user {
            account.current_team_id = current.map(|team| team.id);
        }
        Ok(props! {
            auth => json!({ "user": user }),
            currentTeam => current,
            teams => teams,
        })
    }
}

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

        let mut shared = Self::account_props(user).await?;
        shared.extend(props! {
            name => laravel::config().app.name.clone(),
            canRegister => laravel::config().section::<AuthFeatures>().registration,
            teamsEnabled => laravel::config().section::<AuthFeatures>().teams,
            sidebarOpen => request.cookie("sidebar_state").is_none_or(|state| state == "true"),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
        });
        Ok(shared)
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
