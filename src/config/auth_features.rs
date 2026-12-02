use laravel::config::Section;

#[derive(Debug, Clone, Copy, Section)]
pub struct AuthFeatures {
    #[env("AUTH_TEAMS", default = false)]
    pub teams: bool,
    #[env("AUTH_REGISTRATION", default = true)]
    pub registration: bool,
    #[env("AUTH_EMAIL_VERIFICATION", default = true)]
    pub email_verification: bool,
    #[env("AUTH_PASSWORD_CONFIRMATION", default = true)]
    pub password_confirmation: bool,
}
