use laravel::auth::{Auth, EmailVerification};
use laravel::config::Section;
use laravel::db;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::config::AuthFeatures;
use crate::http::handlers::dashboard;
use crate::http::handlers::teams::invitations;
use crate::models::{Team, User};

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

pub async fn create(
    features: Section<AuthFeatures>,
    session: Session,
    Query(query): Query<super::InvitationQuery>,
) -> laravel::Result<Page> {
    Ok(inertia::render(
        "auth/Register",
        props! {
            passwordRules => super::password_rules(),
            teamInvitation => query.registration_context(&features, &session).await?,
        },
    ))
}

pub async fn store(
    features: Section<AuthFeatures>,
    auth: Auth<User>,
    verification: EmailVerification<User>,
    Query(query): Query<super::InvitationQuery>,
    request: Request,
) -> laravel::Result<Redirect> {
    let session = request.session()?;
    let invitation = query.registration_context(&features, session).await?;
    let form: Registration = request.validate().await?;
    if let Some(invite) = &invitation
        && !invite.email.eq_ignore_ascii_case(&form.email)
    {
        invalid!(email => "Use the email address this invitation was sent to.");
    }

    let (user, team) = db::transaction(async |_| {
        let user = match create!(User {
            name: &form.name,
            email: &form.email,
            password: &form.password,
        })
        .await
        {
            Err(error) if db::is_unique_violation(&error) => {
                invalid!(email => "The email has already been taken.");
            }
            result => result?,
        };
        let team = if features.teams {
            let personal = Team::ensure_personal(&user).await?;
            Some(match &invitation {
                Some(invite) => invitations::join(&invite.code, user.id).await?,
                None => personal,
            })
        } else {
            None
        };
        Ok((user, team))
    })
    .await?;

    if let Some(invite) = invitation {
        session.forget(&invite.session_key());
    }
    auth.login(&user).await?;
    if features.email_verification {
        verification.send_link(&user).await?;
    }

    Ok(match team {
        Some(team) => Redirect::intended(dashboard::team_dashboard, [("team", team.slug)]),
        None => Redirect::intended(dashboard::show, ()),
    })
}
