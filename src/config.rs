use std::env;

/// One component the distribution server publishes.
#[derive(Clone, Debug)]
pub struct Component {
    pub id: &'static str,
    pub repo: String,
    pub tag: String,
    pub manifest: Option<&'static str>,
}

impl Component {
    pub fn manifest_url_is_synthesized(&self) -> bool {
        self.id == "installer"
    }
}

/// The server's configuration. Every address is public; the GitHub token, when
/// present, is only sent to the GitHub API and never written to a response.
#[derive(Clone, Debug)]
pub struct Config {
    pub public_base_url: String,
    pub site_url: String,
    pub github_api_base: String,
    pub token: Option<String>,
    pub installer_version: String,
    pub components: Vec<Component>,
}

fn trim_base(value: String) -> String {
    value.trim().trim_end_matches('/').to_string()
}

fn env_base(name: &str, default: &str) -> Result<String, String> {
    let value = env::var(name).unwrap_or_else(|_| default.to_string());
    let base = trim_base(value);
    if !base.starts_with("https://") {
        return Err(format!("{name} must be an https address"));
    }
    Ok(base)
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let public_base_url = env_base("PUBLIC_BASE_URL", "https://installer.nebula.xyz.ci")?;
        let site_url = env_base("SITE_URL", "https://nebula.xyz.ci")?;
        let github_api_base = env_base("GITHUB_API_BASE", "https://api.github.com")?;
        let token = env::var("GITHUB_TOKEN")
            .ok()
            .map(|token| token.trim().to_string())
            .filter(|token| !token.is_empty());
        let installer_version = env::var("INSTALLER_VERSION")
            .unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_string())
            .trim()
            .to_string();
        if installer_version.is_empty() {
            return Err("INSTALLER_VERSION cannot be empty".to_string());
        }
        let components = vec![
            Component {
                id: "launcher",
                repo: env::var("LAUNCHER_REPO")
                    .unwrap_or_else(|_| "artem205455/Nebula-Launcher".to_string()),
                tag: env::var("LAUNCHER_TAG")
                    .unwrap_or_else(|_| "launcher-stable".to_string()),
                manifest: Some("launcher-manifest.json"),
            },
            Component {
                id: "client",
                repo: env::var("CLIENT_REPO")
                    .unwrap_or_else(|_| "artem205455/Nebula-Client".to_string()),
                tag: env::var("CLIENT_TAG")
                    .unwrap_or_else(|_| "client-stable".to_string()),
                manifest: Some("client-manifest.json"),
            },
            Component {
                id: "installer",
                repo: env::var("INSTALLER_REPO")
                    .unwrap_or_else(|_| "artem205455/Nebula-Installer".to_string()),
                tag: env::var("INSTALLER_TAG")
                    .unwrap_or_else(|_| "installer-stable".to_string()),
                manifest: None,
            },
        ];
        for component in &components {
            split_repo(&component.repo)?;
            if component.tag.trim().is_empty() {
                return Err(format!("the {} release tag cannot be empty", component.id));
            }
        }
        Ok(Self {
            public_base_url,
            site_url,
            github_api_base,
            token,
            installer_version,
            components,
        })
    }

    /// A configuration for the test suite, pointed at a local mock GitHub.
    pub fn for_tests(api_base: String, installer_version: &str) -> Self {
        Self {
            public_base_url: "https://installer.nebula.xyz.ci".to_string(),
            site_url: "https://nebula.xyz.ci".to_string(),
            github_api_base: trim_base(api_base),
            token: None,
            installer_version: installer_version.to_string(),
            components: vec![
                Component {
                    id: "launcher",
                    repo: "nebula/Nebula-Launcher".to_string(),
                    tag: "launcher-stable".to_string(),
                    manifest: Some("launcher-manifest.json"),
                },
                Component {
                    id: "client",
                    repo: "nebula/Nebula-Client".to_string(),
                    tag: "client-stable".to_string(),
                    manifest: Some("client-manifest.json"),
                },
                Component {
                    id: "installer",
                    repo: "nebula/Nebula-Installer".to_string(),
                    tag: "installer-stable".to_string(),
                    manifest: None,
                },
            ],
        }
    }

    pub fn component(&self, id: &str) -> Option<&Component> {
        self.components.iter().find(|component| component.id == id)
    }

    /// The public address of one release asset. Assets are addressed by one
    /// path segment and nothing else; no asset may reach outside its own route.
    pub fn asset_url(&self, component: &Component, asset: &str) -> String {
        format!(
            "{}/{}/stable/{}",
            self.public_base_url, component.id, asset
        )
    }

    /// What a route may publish for one component: its signed manifest, the
    /// installer executable and its checksum, and the packaged components.
    pub fn allows_asset(&self, component: &Component, asset: &str) -> bool {
        if !valid_asset_name(asset) {
            return false;
        }
        match component.id {
            "launcher" => {
                asset == "launcher-manifest.json"
                    || (asset.starts_with("nebula-launcher-") && asset.ends_with(".zip"))
            }
            "client" => {
                asset == "client-manifest.json"
                    || asset == "NebulaClient.steinmod"
                    || (asset.starts_with("nebula-client-") && asset.ends_with(".zip"))
            }
            "installer" => {
                asset == "NebulaInstaller.exe" || asset == "NebulaInstaller.exe.sha256"
            }
            _ => false,
        }
    }
}

/// One path segment: no separators, no dot segments, no percent escapes.
pub fn valid_asset_name(asset: &str) -> bool {
    !asset.is_empty()
        && asset != "."
        && asset != ".."
        && !asset.contains('/')
        && !asset.contains('\\')
        && !asset.contains("..")
        && !asset.chars().any(|c| c.is_control() || c == '%' || c == '?' || c == '#')
}

/// Splits `owner/repository` into its two GitHub names.
pub fn split_repo(repo: &str) -> Result<(String, String), String> {
    let mut parts = repo.trim().split('/');
    let owner = parts.next().unwrap_or_default();
    let name = parts.next().unwrap_or_default();
    if owner.is_empty() || name.is_empty() || parts.next().is_some() {
        return Err(format!(
            "repository {repo:?} is not owner/repository"
        ));
    }
    if owner.contains('/') || name.contains('/') {
        return Err(format!(
            "repository {repo:?} is not owner/repository"
        ));
    }
    Ok((owner.to_string(), name.to_string()))
}

#[cfg(test)]
mod tests {
    use super::{split_repo, valid_asset_name, Component, Config};

    fn component(id: &'static str) -> Component {
        Component {
            id,
            repo: "owner/repo".to_string(),
            tag: "stable".to_string(),
            manifest: None,
        }
    }

    #[test]
    fn asset_names_are_one_safe_path_segment() {
        assert!(valid_asset_name("NebulaClient.steinmod"));
        assert!(valid_asset_name("nebula-launcher-1.2.3.zip"));
        for bad in ["", ".", "..", "../escape", "a/b", "a\\b", "a..b", "a%2fb", "a?b"] {
            assert!(!valid_asset_name(bad), "{bad:?} must be refused");
        }
    }

    #[test]
    fn only_the_published_asset_names_are_allowed() {
        let config = Config::for_tests("http://127.0.0.1:1".to_string(), "0.1.0");
        let launcher = config.component("launcher").unwrap();
        let client = config.component("client").unwrap();
        let installer = config.component("installer").unwrap();

        assert!(config.allows_asset(launcher, "launcher-manifest.json"));
        assert!(config.allows_asset(launcher, "nebula-launcher-1.2.3.zip"));
        assert!(!config.allows_asset(launcher, "herr.txt"));
        assert!(!config.allows_asset(launcher, "../launcher-manifest.json"));

        assert!(config.allows_asset(client, "client-manifest.json"));
        assert!(config.allows_asset(client, "NebulaClient.steinmod"));
        assert!(config.allows_asset(client, "nebula-client-1.0.0.zip"));
        assert!(!config.allows_asset(client, "NebulaClient.steinmod.tmp"));

        assert!(config.allows_asset(installer, "NebulaInstaller.exe"));
        assert!(config.allows_asset(installer, "NebulaInstaller.exe.sha256"));
        assert!(!config.allows_asset(installer, "installer-info.json"));
        assert!(!config.allows_asset(&component("other"), "client-manifest.json"));
    }

    #[test]
    fn release_asset_urls_are_under_the_public_base() {
        let config = Config::for_tests("http://127.0.0.1:1".to_string(), "0.1.0");
        let client = config.component("client").unwrap();
        assert_eq!(
            config.asset_url(client, "NebulaClient.steinmod"),
            "https://installer.nebula.xyz.ci/client/stable/NebulaClient.steinmod"
        );
    }

    #[test]
    fn repository_names_are_owner_slash_repository() {
        assert_eq!(
            split_repo("artem205455/Nebula-Launcher").unwrap(),
            ("artem205455".to_string(), "Nebula-Launcher".to_string())
        );
        assert!(split_repo("no-slash").is_err());
        assert!(split_repo("owner/repo/extra").is_err());
        assert!(split_repo("/repo").is_err());
    }
}
