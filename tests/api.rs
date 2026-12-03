use laravel::testing::prelude::*;

#[laravel::test]
async fn the_api_reports_laravels_version(app: Application) {
    app.get("/api/version")
        .await
        .assert_ok()
        .assert_json(json!({ "laravel": laravel::VERSION }));
}

#[laravel::test]
async fn missing_api_routes_return_a_stateless_404(app: Application) {
    app.post("/api/missing")
        .header("sec-fetch-site", "cross-site")
        .header("accept", "application/json")
        .await
        .assert_not_found()
        .assert_header_contains("content-type", "application/json")
        .assert_header_missing("set-cookie");
}
