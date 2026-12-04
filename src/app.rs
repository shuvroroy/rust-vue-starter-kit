use laravel::cookie::EncryptCookies;
use laravel::foundation::ApplicationBuilder;
use laravel::validation::PasswordRule;
use laravel::{Application, inertia, model};

use crate::config::AuthFeatures;
use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_services(|app| {
            if app.config().app.env.is_production() {
                app.instance(PasswordRule::min(12).mixed_case().numbers().symbols());
            }
        })
        .with_routing(|routing, config| {
            let features = *config.section::<AuthFeatures>();
            routing
                .web(move |route| routes::web::routes(route, &features))
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            middleware.replace(EncryptCookies::except(["appearance", "sidebar_state"]));
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
