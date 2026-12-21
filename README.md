# Nebula Server

The **Rust** distribution API and website for Nebula Launcher, Nebula Installer
and Nebula Client, built with Axum and Tokio. It replaces nothing in a player's
game directory: it streams the published release assets from GitHub and serves the
public pages the Installer and Launcher already point at.

```
Rust · Axum 0.8 · Tokio 1 · reqwest (rustls) · Serde
No database: the release index is GitHub's own list, including asset download
counts. No token, repository name or GitHub address is returned to a client.
```

## What it serves

| Route | What it is |
| --- | --- |
| `/` | The website home: the installation chain and where files go |
| `/download` | Installer, Launcher and Client download rows |
| `/docs` | Public routes, versioned API and the file layout |
| `/versions` | Published release history, newest first |
| `/status` | Service status page and the public health probe |
| `/assets/style.css`, `/assets/site.js` | The site's graphite and blue stylesheet and progressive copy control |
| `/healthz` | JSON status and version; never a token or repository setting |
| `/api` | The route index |
| `/api/v1/health` | Versioned health |
| `/api/v1/components` | Latest release of every component |
| `/api/v1/components/{component}` | Latest release of `installer`, `launcher` or `client` |
| `/api/v1/components/{component}/releases` | The ten most recent releases |
| `/api/v1/versions` | Alias of `/api/v1/components` for tools |
| `/api/v1/stats` | Asset download counts from the latest releases |
| `/installer/stable/installer-info.json` | The installer update description built from its `.exe` and `.sha256` assets |
| `/installer/stable/NebulaInstaller.exe` | Installer executable, streamed |
| `/installer/stable/NebulaInstaller.exe.sha256` | Installer checksum |
| `/launcher/stable/launcher-manifest.json` | Signed launcher manifest, served byte for byte |
| `/launcher/stable/nebula-launcher-{version}.zip` | Launcher package named by its manifest |
| `/client/stable/client-manifest.json` | Signed client manifest, served byte for byte |
| `/client/stable/NebulaClient.steinmod` | Nebula Client Stein mod, embedded in the Stein runtime by the launcher |

Only those asset names are published. Package requests preserve `Range` and
pass `Content-Length`, `Content-Range` and the content type back unchanged.
Every refusal is JSON with an `error` code and a sentence. A missing release or
asset is `404`; a GitHub failure is `502 github_unavailable`. The Versions and
Status pages are always served, even when GitHub cannot be read.

## Configuration

| Variable | Default | Use |
| --- | --- | --- |
| `LISTEN` | `0.0.0.0:39079` | The address and port the server binds |
| `PUBLIC_BASE_URL` | `https://installer.nebula.xyz.ci` | Must be https; the base of every distribution address |
| `SITE_URL` | `https://nebula.xyz.ci` | Must be https; shown on the site and status page |
| `GITHUB_API_BASE` | `https://api.github.com` | Must be https outside tests |
| `GITHUB_TOKEN` | unset | Optional read-only token for the GitHub API; never returned |
| `INSTALLER_VERSION` | this crate's version | The version in `installer-info.json` |
| `LAUNCHER_REPO`, `LAUNCHER_TAG` | `artem205455/Nebula-Launcher`, `launcher-stable` | Release source |
| `CLIENT_REPO`, `CLIENT_TAG` | `artem205455/Nebula-Client`, `client-stable` | Release source |
| `INSTALLER_REPO`, `INSTALLER_TAG` | `artem205455/Nebula-Installer`, `installer-stable` | Release source |

```bash
cargo run
LISTEN=127.0.0.1:39079 PUBLIC_BASE_URL=https://installer.example.test cargo run
```

## Build and test

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build --release
```

Tests start a local mock GitHub server: no network and no credentials are needed.
They cover the APIs, asset filtering, Range forwarding, HTML escaping, installer
checksum parsing, refusals and the website pages. CI runs on GitHub-hosted
`ubuntu-latest`; nothing is uploaded to Actions Artifacts.

The layout of a release is described in
[the Launcher's contract](https://github.com/artem205455/Nebula-Launcher/blob/main/docs/CONTRACT.md).
See [docs/API.md](docs/API.md) for the endpoint reference.

## License

Apache License 2.0. Third-party crates and their licences are listed in
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

Nebula is not an official Minecraft product. It is not approved by or associated
with Mojang or Microsoft.
