use laravel::testing::prelude::*;

#[laravel::test]
async fn the_welcome_page_renders(app: Application) {
    app.get("/")
        .await
        .assert_inertia()
        .component("Welcome")
        .equals("frameworkVersion", laravel::VERSION)
        .equals("canRegister", true)
        .equals("teamsEnabled", false)
        .equals("auth.user", serde_json::Value::Null)
        .equals("sidebarOpen", true)
        .equals("teams", serde_json::json!([]))
        .equals("currentTeam", serde_json::Value::Null);
}

#[laravel::test]
async fn only_the_web_fallback_skips_csrf_protection(app: Application) {
    app.post("/missing")
        .header("sec-fetch-site", "cross-site")
        .await
        .assert_not_found();

    app.post("/login")
        .header("sec-fetch-site", "cross-site")
        .await
        .assert_status(419);
}
