use reqwest::header::{ACCEPT, RANGE};
use serde::Deserialize;

use crate::config::split_repo;

/// Why a GitHub answer could not be used. Messages never contain the token.
#[derive(Debug)]
pub enum GitHubError {
    NotFound,
    Config(String),
    Upstream(String),
}

#[derive(Clone, Debug, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Asset {
    pub name: String,
    pub size: u64,
    /// The API asset address. It needs the token for a private repository.
    pub url: String,
    #[serde(default)]
    pub download_count: Option<u64>,
}

/// A small read-only GitHub client: releases by tag, release history and asset
/// streaming. Nothing is cached and nothing is written to disk.
#[derive(Clone)]
pub struct GitHub {
    http: reqwest::Client,
    api_base: String,
    token: Option<String>,
}

impl GitHub {
    pub fn new(api_base: String, token: Option<String>) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(format!("nebula-server/{}", env!("CARGO_PKG_VERSION")))
            .no_proxy()
            .connect_timeout(std::time::Duration::from_secs(10))
            .build()
            .expect("the HTTP client can be built");
        Self {
            http,
            api_base: api_base.trim_end_matches('/').to_string(),
            token,
        }
    }

    fn authorize(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        let request = request
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header(ACCEPT, "application/vnd.github+json");
        match &self.token {
            Some(token) => request.bearer_auth(token),
            None => request,
        }
    }

    fn repos(&self) -> String {
        format!("{}/repos", self.api_base)
    }

    fn describe_status(&self, status: reqwest::StatusCode) -> GitHubError {
        if status == reqwest::StatusCode::NOT_FOUND {
            GitHubError::NotFound
        } else if status == reqwest::StatusCode::UNAUTHORIZED
            || status == reqwest::StatusCode::FORBIDDEN
        {
            GitHubError::Upstream(format!(
                "GitHub refused the request (HTTP {})",
                status.as_u16()
            ))
        } else {
            GitHubError::Upstream(format!("GitHub answered HTTP {}", status.as_u16()))
        }
    }

    async fn json<T: serde::de::DeserializeOwned>(
        &self,
        response: reqwest::Response,
    ) -> Result<T, GitHubError> {
        if !response.status().is_success() {
            return Err(self.describe_status(response.status()));
        }
        response
            .json::<T>()
            .await
            .map_err(|error| GitHubError::Upstream(format!("GitHub answer is not valid JSON: {error}")))
    }

    pub async fn release_by_tag(&self, repo: &str, tag: &str) -> Result<Release, GitHubError> {
        let (owner, name) = split_repo(repo).map_err(GitHubError::Config)?;
        let url = format!(
            "{}/{}/{}/releases/tags/{}",
            self.repos(),
            owner,
            name,
            tag
        );
        let response = self
            .authorize(self.http.get(url))
            .send()
            .await
            .map_err(|error| GitHubError::Upstream(error.to_string()))?;
        self.json(response).await
    }

    pub async fn releases(&self, repo: &str, limit: usize) -> Result<Vec<Release>, GitHubError> {
        let (owner, name) = split_repo(repo).map_err(GitHubError::Config)?;
        let url = format!("{}/{}/{}/releases", self.repos(), owner, name);
        let response = self
            .authorize(self.http.get(url).query(&[("per_page", limit.min(100))]))
            .send()
            .await
            .map_err(|error| GitHubError::Upstream(error.to_string()))?;
        self.json(response).await
    }

    /// Opens one asset as a stream, forwarding Range. The API asset address is
    /// used (not the browser URL), so a private repository's bytes arrive.
    pub async fn asset_response(
        &self,
        asset: &Asset,
        range: Option<&str>,
    ) -> Result<reqwest::Response, GitHubError> {
        let mut request = self
            .http
            .get(&asset.url)
            .header(ACCEPT, "application/octet-stream");
        if let Some(range) = range {
            request = request.header(RANGE, range);
        }
        if let Some(token) = &self.token {
            request = request.bearer_auth(token);
        }
        let response = request
            .send()
            .await
            .map_err(|error| GitHubError::Upstream(error.to_string()))?;
        if !response.status().is_success() {
            return Err(self.describe_status(response.status()));
        }
        Ok(response)
    }
}
