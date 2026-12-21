use std::sync::Arc;

use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{json, Value};

use crate::config::{valid_asset_name, Component, Config};
use crate::error::ApiError;
use crate::github::{Asset, GitHub, Release};
use crate::site;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub github: GitHub,
}

impl AppState {
    pub fn new(config: Config) -> Self {
        let github = GitHub::new(config.github_api_base.clone(), config.token.clone());
        Self {
            config: Arc::new(config),
            github,
        }
    }
}

/// The whole HTTP surface: the website, its assets, the versioned API and the
/// distribution routes the installer and launcher already call by name.
pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(site::home))
        .route("/download", get(site::download))
        .route("/docs", get(site::docs))
        .route("/versions", get(site::versions))
        .route("/status", get(site::status))
        .route("/assets/style.css", get(site::style))
        .route("/assets/site.js", get(site::script))
        .route("/healthz", get(health))
        .route("/api", get(index))
        .route("/api/v1/health", get(health))
        .route("/api/v1/components", get(components))
        .route("/api/v1/components/{component}", get(component_info))
        .route("/api/v1/components/{component}/releases", get(component_releases))
        .route("/api/v1/versions", get(components))
        .route("/api/v1/stats", get(stats))
        .route("/installer/stable/installer-info.json", get(installer_info))
        .route("/{component}/stable/{asset}", get(distribution))
        .fallback(site::not_found)
        .with_state(state)
}

fn find_component<'a>(config: &'a Config, id: &str) -> Result<&'a Component, ApiError> {
    config.component(id).ok_or_else(|| {
        ApiError::not_found("unknown_component", format!("no component is named {id}"))
    })
}

fn asset_view(config: &Config, component: &Component, asset: &Asset) -> Option<Value> {
    if !config.allows_asset(component, &asset.name) {
        return None;
    }
    Some(json!({
        "name": asset.name,
        "size": asset.size,
        "url": (config.asset_url(component, &asset.name)),
        "downloadCount": (asset.download_count.unwrap_or(0)),
    }))
}

fn assets_view(config: &Config, component: &Component, release: &Release) -> Vec<Value> {
    release
        .assets
        .iter()
        .filter_map(|asset| asset_view(config, component, asset))
        .collect()
}

fn manifest_view(config: &Config, component: &Component, release: &Release) -> Value {
    if let Some(name) = component.manifest {
        if release.assets.iter().any(|asset| asset.name == name) {
            return json!({
                "name": name,
                "url": (config.asset_url(component, name)),
                "synthesized": false,
            });
        }
        return Value::Null;
    }
    json!({
        "name": "installer-info.json",
        "url": (format!("{}/installer/stable/installer-info.json", config.public_base_url)),
        "synthesized": true,
    })
}

fn release_view(config: &Config, component: &Component, release: &Release) -> Value {
    json!({
        "component": component.id,
        "tag": release.tag_name,
        "name": release.name,
        "publishedAt": release.published_at,
        "assets": (assets_view(config, component, release)),
        "manifest": (manifest_view(config, component, release)),
    })
}

async fn latest_release(
    state: &AppState,
    component: &Component,
) -> Result<Release, ApiError> {
    let release = state
        .github
        .release_by_tag(&component.repo, &component.tag)
        .await?;
    if component.manifest.is_some() && manifest_view(&state.config, component, &release).is_null() {
        return Err(ApiError::bad_gateway(
            "release_incomplete",
            format!(
                "the {} release carries no signed manifest",
                component.id
            ),
        ));
    }
    Ok(release)
}

async fn health(State(state): State<AppState>) -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "nebula-server",
        "version": env!("CARGO_PKG_VERSION"),
        "publicBaseUrl": state.config.public_base_url,
        "siteUrl": state.config.site_url,
        "components": (state.config.components.iter().map(|c| c.id).collect::<Vec<_>>()),
    }))
}

/// The route index. It names public addresses and nothing of the GitHub
/// repositories behind them, which are an operator's detail.
async fn index(State(state): State<AppState>) -> Json<Value> {
    let config = &state.config;
    let mut distribution = Vec::new();
    for component in &config.components {
        distribution.push(json!({
            "method": "GET",
            "path": (format!("/{}/stable/{{asset}}", component.id)),
        }));
    }
    distribution.push(json!({
        "method": "GET",
        "path": "/installer/stable/installer-info.json",
    }));
    Json(json!({
        "name": "nebula-server",
        "version": env!("CARGO_PKG_VERSION"),
        "site": config.site_url,
        "api": {
            "version": "v1",
            "endpoints": [
                {"method": "GET", "path": "/api/v1/health"},
                {"method": "GET", "path": "/api/v1/components"},
                {"method": "GET", "path": "/api/v1/components/{component}"},
                {"method": "GET", "path": "/api/v1/components/{component}/releases"},
                {"method": "GET", "path": "/api/v1/versions"},
                {"method": "GET", "path": "/api/v1/stats"},
            ],
        },
        "distribution": distribution,
    }))
}

async fn components(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let mut items = Vec::new();
    for component in &state.config.components {
        let release = latest_release(&state, component).await?;
        items.push(release_view(&state.config, component, &release));
    }
    Ok(Json(json!({
        "api": "v1",
        "components": items,
    })))
}

async fn component_info(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let component = find_component(&state.config, &id)?;
    let release = latest_release(&state, component).await?;
    Ok(Json(release_view(&state.config, component, &release)))
}

async fn component_releases(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let component = find_component(&state.config, &id)?;
    let releases = state.github.releases(&component.repo, 10).await?;
    let items: Vec<Value> = releases
        .iter()
        .map(|release| release_view(&state.config, component, release))
        .collect();
    Ok(Json(json!({
        "api": "v1",
        "component": component.id,
        "releases": items,
    })))
}

async fn stats(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let mut items = Vec::new();
    let mut total: u64 = 0;
    for component in &state.config.components {
        let release = latest_release(&state, component).await?;
        let mut downloads = Vec::new();
        let mut component_total: u64 = 0;
        for asset in &release.assets {
            if !state.config.allows_asset(component, &asset.name) {
                continue;
            }
            let count = asset.download_count.unwrap_or(0);
            component_total += count;
            downloads.push(json!({"asset": asset.name, "downloadCount": count}));
        }
        total += component_total;
        items.push(json!({
            "component": component.id,
            "tag": release.tag_name,
            "downloads": downloads,
            "totalDownloads": component_total,
        }));
    }
    Ok(Json(json!({
        "api": "v1",
        "components": items,
        "totalDownloads": total,
    })))
}

async fn installer_info(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let component = find_component(&state.config, "installer")?;
    let release = state
        .github
        .release_by_tag(&component.repo, &component.tag)
        .await?;
    let executable = release
        .assets
        .iter()
        .find(|asset| asset.name == "NebulaInstaller.exe")
        .ok_or_else(|| {
            ApiError::bad_gateway(
                "release_incomplete",
                "the installer release carries no NebulaInstaller.exe",
            )
        })?;
    let checksum = release
        .assets
        .iter()
        .find(|asset| asset.name == "NebulaInstaller.exe.sha256")
        .ok_or_else(|| {
            ApiError::bad_gateway(
                "release_incomplete",
                "the installer release carries no NebulaInstaller.exe.sha256",
            )
        })?;
    let response = state.github.asset_response(checksum, None).await?;
    let bytes = response.bytes().await.map_err(|error| {
        ApiError::bad_gateway("github_unavailable", format!("the checksum could not be read: {error}"))
    })?;
    if bytes.len() > 64 * 1024 {
        return Err(ApiError::bad_gateway(
            "release_incomplete",
            "the installer checksum file is larger than 64 KiB",
        ));
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| {
        ApiError::bad_gateway(
            "release_incomplete",
            "the installer checksum file is not UTF-8",
        )
    })?;
    let digest = parse_checksum(text).ok_or_else(|| {
        ApiError::bad_gateway(
            "release_incomplete",
            "the installer checksum file carries no SHA-256",
        )
    })?;
    Ok(Json(json!({
        "name": "Nebula Installer",
        "version": state.config.installer_version,
        "channel": "stable",
        "url": (state.config.asset_url(component, &executable.name)),
        "checksumUrl": (state.config.asset_url(component, &checksum.name)),
        "size": executable.size,
        "sha256": digest,
        "notes": (format!("Nebula Installer {}", state.config.installer_version)),
    })))
}

/// The first digest in a sha256sum style file: "<digest>  <file>".
fn parse_checksum(text: &str) -> Option<String> {
    for line in text.lines() {
        let Some(digest) = line.split_whitespace().next() else {
            continue;
        };
        if digest.len() == 64 && digest.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(digest.to_ascii_lowercase());
        }
        return None;
    }
    None
}

fn content_type_for(name: &str) -> &'static str {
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

/// One published file, streamed from the component's GitHub release. Range is
/// forwarded and Content-Length, Content-Range, ETag and the content type are
/// passed back unchanged; only the component, the channel and the asset name are
/// accepted, never a path into GitHub.
async fn distribution(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((component_id, asset)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    let component = find_component(&state.config, &component_id)?;
    if !valid_asset_name(&asset) || !state.config.allows_asset(component, &asset) {
        return Err(ApiError::not_found(
            "asset_not_found",
            format!("no published asset is named {asset}"),
        ));
    }
    let release = state
        .github
        .release_by_tag(&component.repo, &component.tag)
        .await?;
    let found = release
        .assets
        .into_iter()
        .find(|candidate| candidate.name == asset)
        .ok_or_else(|| {
            ApiError::not_found(
                "asset_not_found",
                format!("the {} release carries no {asset}", component.id),
            )
        })?;
    let range = headers
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok());
    let upstream = state.github.asset_response(&found, range).await?;
    let status =
        StatusCode::from_u16(upstream.status().as_u16()).unwrap_or(StatusCode::OK);
    let content_type = HeaderValue::from_static(content_type_for(&found.name));
    let mut builder = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "no-store");
    for name in [
        header::CONTENT_LENGTH,
        header::CONTENT_RANGE,
        header::ETAG,
        header::LAST_MODIFIED,
    ] {
        if let Some(value) = upstream.headers().get(&name) {
            builder = builder.header(name, value.clone());
        }
    }
    builder
        .body(Body::from_stream(upstream.bytes_stream()))
        .map_err(|error| ApiError::internal(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::{content_type_for, parse_checksum};

    #[test]
    fn checksum_is_the_first_valid_digest_of_a_sha256sum_file() {
        let digest = "ab".repeat(32);
        assert_eq!(
            parse_checksum(&format!("{digest}  NebulaInstaller.exe\n")),
            Some(digest.clone())
        );
        assert_eq!(
            parse_checksum(&format!("  {}  file\n", digest.to_uppercase())),
            Some(digest)
        );
        assert_eq!(parse_checksum("not a digest\n"), None);
        assert_eq!(parse_checksum(""), None);
        assert_eq!(parse_checksum(&format!("{}g\n", "a".repeat(63))), None);
    }

    #[test]
    fn content_type_follows_the_published_file_kind() {
        assert_eq!(
            content_type_for("client-manifest.json"),
            "application/json; charset=utf-8"
        );
        assert_eq!(
            content_type_for("NebulaInstaller.exe.sha256"),
            "text/plain; charset=utf-8"
        );
        assert_eq!(
            content_type_for("NebulaInstaller.exe"),
            "application/vnd.microsoft.portable-executable"
        );
        assert_eq!(
            content_type_for("NebulaClient.steinmod"),
            "application/octet-stream"
        );
    }
}
