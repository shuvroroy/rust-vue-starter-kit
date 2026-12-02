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
