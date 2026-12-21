use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use axum::body::{to_bytes, Body};
use axum::extract::{Path, State};
use axum::http::header::{
    AUTHORIZATION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, RANGE,
};
use axum::http::{HeaderMap, Request, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{json, Value};
use tower::ServiceExt;

use nebula_server::api::{router, AppState};
use nebula_server::config::Config;

const TOKEN: &str = "test-token";
const LAUNCHER_MANIFEST: &[u8] = br#"{"schema":2,"component":"launcher"}"#;
const LAUNCHER_PACKAGE: &[u8] = b"launcher-package";
const CLIENT_MANIFEST: &[u8] = br#"{"schema":2,"component":"client"}"#;
const CLIENT_MOD: &[u8] = b"PK\x03\x04NebulaClient.steinmod-fixture-bytes";
const INSTALLER_EXE: &[u8] = b"MZ-nebula-installer-fixture";
const INSTALLER_CHECKSUM: &[u8] =
    b"abababababababababababababababababababababababababababababababab  NebulaInstaller.exe\n";

#[derive(Clone)]
struct MockState {
    base: String,
    require_token: bool,
    fail: Arc<AtomicBool>,
    seen: Arc<Mutex<Vec<(String, String)>>>,
}

fn asset(base: &str, name: &str, bytes: &[u8], downloads: u64) -> Value {
    json!({
        "name": name,
        "size": bytes.len(),
        "url": (format!("{base}/api-assets/{name}")),
        "browser_download_url": (format!("{base}/api-assets/{name}")),
        "download_count": downloads,
    })
}

fn release(base: &str, repo: &str, tag: &str) -> Option<Value> {
    let assets = match (repo, tag) {
        ("Nebula-Launcher", "launcher-stable") => vec![
            asset(base, "launcher-manifest.json", LAUNCHER_MANIFEST, 7),
            asset(base, "nebula-launcher-1.2.3.zip", LAUNCHER_PACKAGE, 10),
            asset(base, "notes.txt", b"not published by a route", 99),
        ],
        ("Nebula-Client", "client-stable") => vec![
            asset(base, "client-manifest.json", CLIENT_MANIFEST, 3),
            asset(base, "NebulaClient.steinmod", CLIENT_MOD, 42),
            asset(base, "notes.txt", b"not published by a route", 99),
        ],
        ("Nebula-Installer", "installer-stable") => vec![
            asset(base, "NebulaInstaller.exe", INSTALLER_EXE, 5),
            asset(base, "NebulaInstaller.exe.sha256", INSTALLER_CHECKSUM, 1),
        ],
        _ => return None,
    };
    Some(json!({
        "tag_name": tag,
        "name": tag,
        "published_at": "2026-12-21T12:00:00Z",
        "assets": assets,
    }))
}

fn record_and_authorize(state: &MockState, headers: &HeaderMap, path: &str) -> bool {
    let auth = headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_string();
    state.seen.lock().unwrap().push((path.to_string(), auth.clone()));
    if state.fail.load(Ordering::SeqCst) {
        return true;
    }
    !state.require_token || auth == format!("Bearer {TOKEN}")
}

async fn mock_release(
    State(state): State<MockState>,
    headers: HeaderMap,
    Path((owner, repo, tag)): Path<(String, String, String)>,
) -> Response {
    let path = format!("/repos/{owner}/{repo}/releases/tags/{tag}");
    if state.fail.load(Ordering::SeqCst) {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"message": "not now"})))
            .into_response();
    }
    if !record_and_authorize(&state, &headers, &path) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"message": "Requires authentication"})),
        )
            .into_response();
    }
    match release(&state.base, &repo, &tag) {
        Some(release) => Json(release).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({"message": "Not Found"})),
        )
            .into_response(),
    }
}

async fn mock_releases(
    State(state): State<MockState>,
    headers: HeaderMap,
    Path((owner, repo)): Path<(String, String)>,
) -> Response {
    let path = format!("/repos/{owner}/{repo}/releases");
    if state.fail.load(Ordering::SeqCst) {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"message": "not now"})))
            .into_response();
    }
    if !record_and_authorize(&state, &headers, &path) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"message": "Requires authentication"})),
        )
            .into_response();
    }
    let mut releases = Vec::new();
    match repo.as_str() {
        "Nebula-Launcher" => {
            if let Some(latest) = release(&state.base, &repo, "launcher-stable") {
                releases.push(latest);
            }
            // A fixture tag with markup proves the website escapes GitHub text.
            if let Some(older) = release(&state.base, &repo, "launcher-stable") {
                let mut older = older;
                older["tag_name"] = json!("launcher-<next>");
                releases.push(older);
            }
        }
        "Nebula-Client" => {
            if let Some(latest) = release(&state.base, &repo, "client-stable") {
                releases.push(latest);
            }
        }
        "Nebula-Installer" => {
            if let Some(latest) = release(&state.base, &repo, "installer-stable") {
                releases.push(latest);
            }
        }
        _ => {}
    }
    Json(Value::Array(releases)).into_response()
}

fn fixture_type(name: &str) -> &'static str {
    if name.ends_with(".json") {
        "application/json; charset=utf-8"
    } else if name.ends_with(".sha256") {
        "text/plain; charset=utf-8"
    } else if name.ends_with(".exe") {
        "application/vnd.microsoft.portable-executable"
    } else {
        "application/octet-stream"
    }
}

fn fixture(name: &str) -> Option<&'static [u8]> {
    match name {
        "launcher-manifest.json" => Some(LAUNCHER_MANIFEST),
        "nebula-launcher-1.2.3.zip" => Some(LAUNCHER_PACKAGE),
        "client-manifest.json" => Some(CLIENT_MANIFEST),
        "NebulaClient.steinmod" => Some(CLIENT_MOD),
        "NebulaInstaller.exe" => Some(INSTALLER_EXE),
        "NebulaInstaller.exe.sha256" => Some(INSTALLER_CHECKSUM),
        _ => None,
    }
}

async fn mock_asset(
    State(state): State<MockState>,
    headers: HeaderMap,
    Path(name): Path<String>,
) -> Response {
    let path = format!("/api-assets/{name}");
    if state.fail.load(Ordering::SeqCst) {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"message": "not now"})))
            .into_response();
    }
    if !record_and_authorize(&state, &headers, &path) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"message": "Requires authentication"})),
        )
            .into_response();
    }
    let Some(data) = fixture(&name) else {
        return (StatusCode::NOT_FOUND, Json(json!({"message": "Not Found"})))
            .into_response();
    };
    if let Some(range) = headers.get(RANGE).and_then(|value| value.to_str().ok()) {
        if let Some(spec) = range.strip_prefix("bytes=") {
            let mut parts = spec.split('-');
            let start = parts.next().and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
            let end = parts
                .next()
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(data.len().saturating_sub(1))
                .min(data.len().saturating_sub(1));
            let slice = data[start..=end].to_vec();
            return Response::builder()
                .status(StatusCode::PARTIAL_CONTENT)
                .header(CONTENT_TYPE, fixture_type(&name))
                .header(CONTENT_RANGE, format!("bytes {start}-{end}/{}", data.len()))
                .header(CONTENT_LENGTH, slice.len().to_string())
                .body(Body::from(slice))
                .expect("the range response can be built");
        }
    }
    Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, fixture_type(&name))
        .header(CONTENT_LENGTH, data.len().to_string())
        .body(Body::from(data.to_vec()))
        .expect("the asset response can be built")
}

async fn mock_server() -> (MockState, String) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("the mock server can bind");
    let address = listener.local_addr().expect("the mock address is known");
    let base = format!("http://{address}");
    let mock = MockState {
        base: base.clone(),
        require_token: true,
        fail: Arc::new(AtomicBool::new(false)),
        seen: Arc::new(Mutex::new(Vec::new())),
    };
    let app = Router::new()
        .route("/repos/{owner}/{repo}/releases/tags/{tag}", get(mock_release))
        .route("/repos/{owner}/{repo}/releases", get(mock_releases))
        .route("/api-assets/{name}", get(mock_asset))
        .with_state(mock.clone());
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (mock, base)
}

async fn setup() -> (Router, MockState) {
    let (mock, base) = mock_server().await;
    let mut config = Config::for_tests(base, "1.2.3");
    config.token = Some(TOKEN.to_string());
    (router(AppState::new(config)), mock)
}

async fn request_get(app: &Router, uri: &str) -> (StatusCode, HeaderMap, Vec<u8>) {
    let response = app
        .clone()
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .expect("the request is answered");
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("the body can be read");
    (status, headers, bytes.to_vec())
}

async fn get_with_headers(app: &Router, uri: &str, extra: &[(&str, &str)]) -> (StatusCode, HeaderMap, Vec<u8>) {
    let mut builder = Request::builder().uri(uri);
    for (name, value) in extra {
        builder = builder.header(*name, *value);
    }
    let response = app
        .clone()
        .oneshot(builder.body(Body::empty()).unwrap())
        .await
        .expect("the request is answered");
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("the body can be read");
    (status, headers, bytes.to_vec())
}

fn body_json(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).expect("the body is JSON")
}

fn header_str<'a>(headers: &'a HeaderMap, name: &str) -> &'a str {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
}

#[tokio::test]
async fn health_and_route_index_do_not_leak_configuration() {
    let (app, mock) = setup().await;
    let (status, _, body) = request_get(&app, "/healthz").await;
    assert_eq!(status, StatusCode::OK);
    let text = String::from_utf8(body.clone()).unwrap();
    assert!(!text.contains(TOKEN));
    assert!(!text.contains("nebula/Nebula-Launcher"));
    let json = body_json(&body);
    assert_eq!(json["status"], "ok");
    assert_eq!(json["service"], "nebula-server");
    assert_eq!(json["components"], json!(["launcher", "client", "installer"]));

    let (status, _, body) = request_get(&app, "/api").await;
    assert_eq!(status, StatusCode::OK);
    let text = String::from_utf8(body.clone()).unwrap();
    assert!(!text.contains(TOKEN));
    assert!(!text.contains("nebula/Nebula-Client"));
    let json = body_json(&body);
    assert_eq!(json["api"]["version"], "v1");
    assert_eq!(json["distribution"][0]["path"], "/launcher/stable/{asset}");
    assert_eq!(json["distribution"][1]["path"], "/client/stable/{asset}");
    assert_eq!(json["distribution"][2]["path"], "/installer/stable/{asset}");
    assert_eq!(json["distribution"][3]["path"], "/installer/stable/installer-info.json");
    assert!(mock.seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn components_expose_allowed_assets_only() {
    let (app, mock) = setup().await;
    let (status, _, body) = request_get(&app, "/api/v1/components").await;
    assert_eq!(status, StatusCode::OK);
    let text = String::from_utf8(body.clone()).unwrap();
    assert!(!text.contains(TOKEN));
    assert!(!text.contains("notes.txt"));
    let json = body_json(&body);
    let components = json["components"].as_array().unwrap();
    assert_eq!(components.len(), 3);

    let launcher = &components[0];
    assert_eq!(launcher["component"], "launcher");
    assert_eq!(launcher["tag"], "launcher-stable");
    assert_eq!(
        launcher["manifest"]["url"],
        "https://installer.nebula.xyz.ci/launcher/stable/launcher-manifest.json"
    );
    assert_eq!(launcher["manifest"]["synthesized"], false);
    let names: Vec<&str> = launcher["assets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|asset| asset["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, vec!["launcher-manifest.json", "nebula-launcher-1.2.3.zip"]);
    assert_eq!(launcher["assets"][0]["downloadCount"], 7);
    assert_eq!(launcher["assets"][1]["downloadCount"], 10);
    assert_eq!(
        launcher["assets"][1]["url"],
        "https://installer.nebula.xyz.ci/launcher/stable/nebula-launcher-1.2.3.zip"
    );

    let client = &components[1];
    let names: Vec<&str> = client["assets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|asset| asset["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, vec!["client-manifest.json", "NebulaClient.steinmod"]);
    assert_eq!(
        client["assets"][1]["url"],
        "https://installer.nebula.xyz.ci/client/stable/NebulaClient.steinmod"
    );

    let installer = &components[2];
    assert_eq!(installer["manifest"]["synthesized"], true);
    assert_eq!(
        installer["manifest"]["url"],
        "https://installer.nebula.xyz.ci/installer/stable/installer-info.json"
    );

    let (status, _, body) = request_get(&app, "/api/v1/components/client").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body_json(&body)["component"], "client");

    let (status, _, body) = request_get(&app, "/api/v1/components/unknown").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body_json(&body)["error"], "unknown_component");

    let (status, _, body) = request_get(&app, "/api/v1/components/client/releases").await;
    assert_eq!(status, StatusCode::OK);
    let json = body_json(&body);
    assert_eq!(json["releases"][0]["tag"], "client-stable");

    let seen = mock.seen.lock().unwrap();
    assert!(!seen.is_empty());
    assert!(seen.iter().all(|(path, auth)| path.starts_with("/repos/")
        && auth == &format!("Bearer {TOKEN}")));
}

#[tokio::test]
async fn stats_count_only_published_assets() {
    let (app, _mock) = setup().await;
    let (status, _, body) = request_get(&app, "/api/v1/stats").await;
    assert_eq!(status, StatusCode::OK);
    let json = body_json(&body);
    assert_eq!(json["totalDownloads"], 68);
    let launcher = &json["components"][0];
    assert_eq!(launcher["totalDownloads"], 17);
    assert_eq!(launcher["downloads"][0]["asset"], "launcher-manifest.json");
    let client = &json["components"][1];
    assert_eq!(client["totalDownloads"], 45);
    let installer = &json["components"][2];
    assert_eq!(installer["totalDownloads"], 6);
}

#[tokio::test]
async fn installer_info_is_built_from_pinned_release_assets() {
    let (app, _mock) = setup().await;
    let (status, _, body) = request_get(&app, "/installer/stable/installer-info.json").await;
    assert_eq!(status, StatusCode::OK);
    let json = body_json(&body);
    assert_eq!(json["name"], "Nebula Installer");
    assert_eq!(json["version"], "1.2.3");
    assert_eq!(json["channel"], "stable");
    assert_eq!(
        json["url"],
        "https://installer.nebula.xyz.ci/installer/stable/NebulaInstaller.exe"
    );
    assert_eq!(
        json["checksumUrl"],
        "https://installer.nebula.xyz.ci/installer/stable/NebulaInstaller.exe.sha256"
    );
    assert_eq!(json["size"], INSTALLER_EXE.len() as u64);
    assert_eq!(json["sha256"], "ab".repeat(32));
    assert_eq!(json["notes"], "Nebula Installer 1.2.3");
}

#[tokio::test]
async fn distribution_streams_bytes_and_preserves_range_headers() {
    let (app, mock) = setup().await;
    let (status, headers, body) = request_get(&app, "/launcher/stable/launcher-manifest.json").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_slice(), LAUNCHER_MANIFEST);
    assert_eq!(header_str(&headers, CONTENT_TYPE.as_str()), "application/json; charset=utf-8");
    assert_eq!(
        header_str(&headers, CONTENT_LENGTH.as_str()).to_string(),
        LAUNCHER_MANIFEST.len().to_string()
    );
    assert_eq!(header_str(&headers, "accept-ranges"), "bytes");

    let (status, headers, body) = request_get(&app, "/client/stable/NebulaClient.steinmod").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_slice(), CLIENT_MOD);
    assert_eq!(
        header_str(&headers, CONTENT_LENGTH.as_str()).to_string(),
        CLIENT_MOD.len().to_string()
    );

    let (status, headers, body) = get_with_headers(
        &app,
        "/client/stable/NebulaClient.steinmod",
        &[(RANGE.as_str(), "bytes=1-4")],
    )
    .await;
    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(body.as_slice(), &CLIENT_MOD[1..=4]);
    assert_eq!(header_str(&headers, CONTENT_LENGTH.as_str()), "4");
    assert_eq!(
        header_str(&headers, CONTENT_RANGE.as_str()).to_string(),
        format!("bytes 1-4/{}", CLIENT_MOD.len())
    );

    let (status, _, body) = request_get(&app, "/launcher/stable/notes.txt").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body_json(&body)["error"], "asset_not_found");

    let (status, _, body) = request_get(&app, "/unknown/stable/launcher-manifest.json").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body_json(&body)["error"], "unknown_component");

    let seen = mock.seen.lock().unwrap();
    assert!(seen.iter().any(|(path, _)| path == "/api-assets/NebulaClient.steinmod"));
    assert!(seen.iter().all(|(_, auth)| auth == &format!("Bearer {TOKEN}")));
}

#[tokio::test]
async fn website_pages_and_styles_are_served() {
    let (app, _mock) = setup().await;
    let (status, headers, body) = request_get(&app, "/").await;
    assert_eq!(status, StatusCode::OK);
    assert!(header_str(&headers, CONTENT_TYPE.as_str()).starts_with("text/html"));
    let html = String::from_utf8(body).unwrap();
    assert!(html.contains("One installer."));
    assert!(html.contains("versions/1.8.9-SteinLoader/nebula/NebulaClient.jar"));
    assert!(html.contains("Stein Loader"));
    assert!(html.contains("href=\"/download\""));

    let (status, _, body) = request_get(&app, "/download").await;
    assert_eq!(status, StatusCode::OK);
    let html = String::from_utf8(body).unwrap();
    assert!(html.contains("/installer/stable/NebulaInstaller.exe"));
    assert!(html.contains("/client/stable/NebulaClient.steinmod"));
    assert!(html.contains("/launcher/stable/launcher-manifest.json"));
    assert!(html.contains("Windows 10 x86 is not supported"));

    let (status, _, body) = request_get(&app, "/docs").await;
    assert_eq!(status, StatusCode::OK);
    let html = String::from_utf8(body).unwrap();
    assert!(html.contains("/api/v1/components"));
    assert!(html.contains("versions/1.8.9-SteinLoader/"));
    assert!(html.contains("Range"));

    let (status, headers, body) = request_get(&app, "/status").await;
    assert_eq!(status, StatusCode::OK);
    assert!(header_str(&headers, CONTENT_TYPE.as_str()).starts_with("text/html"));
    let html = String::from_utf8(body).unwrap();
    assert!(html.contains("href=\"/healthz\""));
    assert!(html.contains("https://installer.nebula.xyz.ci"));

    let (status, headers, body) = request_get(&app, "/assets/style.css").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(header_str(&headers, CONTENT_TYPE.as_str()), "text/css; charset=utf-8");
    assert!(header_str(&headers, "x-content-type-options") == "nosniff");
    let css = String::from_utf8(body).unwrap();
    assert!(css.contains("prefers-reduced-motion"));
    assert!(css.contains("--accent: #4fb3ff"));

    let (status, headers, body) = request_get(&app, "/assets/site.js").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(header_str(&headers, CONTENT_TYPE.as_str()), "text/javascript; charset=utf-8");
    assert!(String::from_utf8(body).unwrap().contains("navigator.clipboard"));
}

#[tokio::test]
async fn versions_page_lists_releases_and_escapes_tags() {
    let (app, _mock) = setup().await;
    let (status, _, body) = request_get(&app, "/versions").await;
    assert_eq!(status, StatusCode::OK);
    let html = String::from_utf8(body).unwrap();
    assert!(html.contains("launcher-stable"));
    assert!(html.contains("launcher-&lt;next&gt;"));
    assert!(!html.contains("launcher-<next>"));
    assert!(html.contains("client-stable"));
    assert!(html.contains("installer-stable"));
    assert!(html.contains("Signed manifest"));
}

#[tokio::test]
async fn upstream_failures_are_json_and_do_not_break_the_versions_page() {
    let (app, mock) = setup().await;
    mock.fail.store(true, Ordering::SeqCst);
    let (status, _, body) = request_get(&app, "/api/v1/components").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    let json = body_json(&body);
    assert_eq!(json["error"], "github_unavailable");
    assert!(!String::from_utf8(body).unwrap().contains(TOKEN));

    let (status, _, body) = request_get(&app, "/launcher/stable/launcher-manifest.json").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert_eq!(body_json(&body)["error"], "github_unavailable");

    let (status, _, body) = request_get(&app, "/versions").await;
    assert_eq!(status, StatusCode::OK);
    let html = String::from_utf8(body).unwrap();
    assert!(html.contains("could not be read from GitHub right now"));
    assert!(html.contains("launcher"));
    assert!(!html.contains(TOKEN));

    mock.fail.store(false, Ordering::SeqCst);
    let (status, _, _) = request_get(&app, "/api/v1/health").await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn unknown_routes_refuse_in_their_own_shape() {
    let (app, _mock) = setup().await;

    // An API path is JSON with the error code every other refusal carries.
    let (status, headers, body) = request_get(&app, "/api/v1/nothing").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(header_str(&headers, CONTENT_TYPE.as_str()).starts_with("application/json"));
    let json = body_json(&body);
    assert_eq!(json["error"], "not_found");
    assert!(json["message"].as_str().unwrap().contains("/api/v1/nothing"));

    // A browser route is the site's shell with its navigation and a way back.
    let (status, headers, body) = request_get(&app, "/missing/page").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(header_str(&headers, CONTENT_TYPE.as_str()).starts_with("text/html"));
    let html = String::from_utf8(body).unwrap();
    assert!(html.contains("Page not found"));
    assert!(html.contains("/missing/page"));
    assert!(html.contains("href=\"/download\""));
    assert!(html.contains("Skip to content"));
}
