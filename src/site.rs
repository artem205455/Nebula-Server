use axum::body::Body;
use axum::extract::{OriginalUri, State};
use axum::http::{header, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::Json;
use serde_json::json;

use crate::api::AppState;
use crate::github::Release;

const PAGE: &str = r##"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="color-scheme" content="dark">
  <title>{{title}}</title>
  <link rel="stylesheet" href="/assets/style.css">
  <script src="/assets/site.js" defer></script>
</head>
<body>
  <a class="skip-link" href="#main">Skip to content</a>
  <header class="site-header">
    <a class="brand" href="/" aria-label="Nebula home">
      <span class="brand-mark" aria-hidden="true"></span>
      <span>Nebula</span>
    </a>
    <nav class="site-nav" aria-label="Site">{{nav}}</nav>
  </header>
  <main id="main">{{body}}</main>
  <footer class="site-footer">
    <p>Nebula is not an official Minecraft product. It is not approved by or associated with Mojang or Microsoft.</p>
    <p class="footer-links"><a href="/docs">Documentation</a><a href="/status">Service status</a><a href="/api">API index</a></p>
  </footer>
</body>
</html>
"##;

const STYLE: &str = r#":root {
  --bg: #0b1015;
  --surface: #111921;
  --surface-raised: #16212b;
  --line: #223240;
  --text: #e8eef5;
  --muted: #8ea2b5;
  --accent: #4fb3ff;
  --accent-ink: #04121e;
  --warning: #f0c36b;
  --radius: 10px;
  --measure: 68ch;
  --font-sans: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif;
  --font-mono: ui-monospace, SFMono-Regular, Menlo, Consolas, "Liberation Mono", monospace;
}

* { box-sizing: border-box; }
html { background: var(--bg); color: var(--text); font-family: var(--font-sans); }
body { margin: 0; min-height: 100vh; display: flex; flex-direction: column; font-size: 17px; line-height: 1.65; }
a { color: var(--accent); text-underline-offset: 3px; }
a:hover { color: #9ad4ff; }
:focus-visible { outline: 2px solid var(--accent); outline-offset: 3px; border-radius: 4px; }
.skip-link { position: absolute; left: -9999px; top: 0; padding: 10px 14px; background: var(--accent); color: var(--accent-ink); z-index: 10; }
.skip-link:focus { left: 16px; top: 12px; }
.site-header { display: flex; align-items: center; justify-content: space-between; gap: 24px; max-width: 1120px; width: 100%; margin: 0 auto; padding: 24px 28px; border-bottom: 1px solid var(--line); }
.brand { display: inline-flex; align-items: center; gap: 10px; color: var(--text); font-weight: 650; letter-spacing: 0.02em; text-decoration: none; font-size: 1.05rem; }
.brand-mark { width: 22px; height: 22px; border: 2px solid var(--accent); border-radius: 50%; position: relative; display: inline-block; }
.brand-mark::after { content: ""; position: absolute; width: 5px; height: 5px; border-radius: 50%; background: var(--accent); right: -3px; top: 3px; }
.site-nav { display: flex; align-items: center; flex-wrap: wrap; gap: 6px; }
.nav-link { color: var(--muted); text-decoration: none; padding: 6px 11px; border-radius: 8px; font-size: 0.92rem; }
.nav-link:hover { color: var(--text); background: var(--surface); }
.nav-link.active { color: var(--text); background: var(--surface-raised); box-shadow: inset 0 0 0 1px var(--line); }
main { flex: 1; width: 100%; }
.wrap { max-width: 1120px; margin: 0 auto; padding: 56px 28px 72px; }
.kicker { margin: 0 0 18px; color: var(--muted); font-size: 0.9rem; letter-spacing: 0.01em; }
h1, h2, h3 { margin: 0; line-height: 1.12; letter-spacing: -0.02em; font-weight: 650; }
h1 { font-size: clamp(2.45rem, 6.4vw, 4.6rem); letter-spacing: -0.035em; }
h2 { font-size: clamp(1.55rem, 3.4vw, 2.15rem); }
h3 { font-size: 1.1rem; letter-spacing: -0.01em; }
p { margin: 0 0 1em; max-width: var(--measure); }
.lede { font-size: clamp(1.08rem, 2vw, 1.3rem); line-height: 1.55; color: #c7d5e3; margin-top: 22px; }
.hero { display: grid; grid-template-columns: minmax(0, 1.25fr) minmax(280px, 0.85fr); align-items: center; gap: clamp(36px, 7vw, 88px); padding-top: 14px; }
.actions { display: flex; flex-wrap: wrap; align-items: center; gap: 12px 22px; margin-top: 30px; }
.primary, .quiet { display: inline-flex; align-items: center; justify-content: center; min-height: 44px; padding: 0 20px; border-radius: var(--radius); font-weight: 600; font-size: 0.98rem; text-decoration: none; }
.primary { background: var(--accent); color: var(--accent-ink); border: 1px solid var(--accent); }
.primary:hover { background: #80cbff; color: var(--accent-ink); }
.quiet { color: var(--text); border: 1px solid var(--line); background: transparent; }
.quiet:hover { background: var(--surface); color: var(--text); }
.chain { list-style: none; margin: 0; padding: 0; border-left: 1px solid var(--line); }
.chain li { position: relative; padding: 0 0 30px 26px; }
.chain li:last-child { padding-bottom: 0; }
.chain li::before { content: ""; position: absolute; left: -4px; top: 9px; width: 7px; height: 7px; border-radius: 50%; background: var(--bg); border: 1px solid var(--accent); }
.chain .count { display: block; font-family: var(--font-mono); font-size: 0.78rem; color: var(--accent); margin-bottom: 5px; }
.chain strong { display: block; font-size: 1.02rem; margin-bottom: 5px; }
.chain span.chain-copy { display: block; color: var(--muted); font-size: 0.92rem; line-height: 1.55; }
.chain code, .path, code { font-family: var(--font-mono); font-size: 0.83em; color: #c9d8e6; overflow-wrap: anywhere; }
.chain-caption { color: var(--muted); font-size: 0.86rem; margin: 0 0 18px; }
.manifest-strip { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 26px; margin-top: 76px; padding-top: 26px; border-top: 1px solid var(--line); }
.manifest-strip h2 { font-size: 1rem; letter-spacing: -0.01em; margin-bottom: 8px; }
.manifest-strip p { color: var(--muted); font-size: 0.92rem; margin: 0; }
.page-head { margin-bottom: 40px; }
.page-head p { margin-top: 18px; }
.section { margin-top: 48px; }
.section h2 { margin-bottom: 18px; }
.rows { border-top: 1px solid var(--line); margin-top: 24px; }
.row { display: grid; grid-template-columns: minmax(170px, 0.9fr) minmax(0, 1.5fr) auto; align-items: center; gap: 18px; padding: 18px 0; border-bottom: 1px solid var(--line); }
.row p { margin: 0; color: var(--muted); font-size: 0.92rem; }
.row .name { color: var(--text); font-weight: 600; overflow-wrap: anywhere; }
.row .meta { color: var(--muted); font-size: 0.84rem; }
.row-actions { display: flex; flex-wrap: wrap; gap: 8px 14px; justify-content: flex-end; }
.button, .copy { appearance: none; font: inherit; font-size: 0.9rem; font-weight: 600; border-radius: 8px; min-height: 38px; padding: 0 14px; display: inline-flex; align-items: center; text-decoration: none; cursor: pointer; border: 1px solid var(--line); background: var(--surface); color: var(--text); }
.button:hover, .copy:hover { border-color: var(--accent); color: var(--text); }
.copied { border-color: var(--accent); color: var(--accent); }
.definition { display: grid; grid-template-columns: minmax(180px, 0.7fr) minmax(0, 1.6fr); gap: 10px 26px; margin: 0; }
.definition dt { color: var(--text); font-family: var(--font-mono); font-size: 0.84rem; padding-top: 3px; overflow-wrap: anywhere; }
.definition dd { color: var(--muted); margin: 0 0 16px; }
.callout { border-left: 2px solid var(--accent); padding: 2px 0 2px 18px; color: #c7d5e3; margin: 26px 0; }
.notice { border-left: 2px solid var(--warning); padding: 2px 0 2px 18px; color: #d8c9a5; margin: 26px 0; }
.release { padding: 18px 0; border-bottom: 1px solid var(--line); }
.release h3 { font-family: var(--font-mono); font-weight: 500; font-size: 0.95rem; letter-spacing: 0; }
.release p { margin: 6px 0 0; color: var(--muted); font-size: 0.88rem; }
.release-links { display: flex; flex-wrap: wrap; gap: 6px 14px; margin-top: 8px; font-size: 0.9rem; }
.site-footer { border-top: 1px solid var(--line); max-width: 1120px; width: 100%; margin: 0 auto; padding: 26px 28px 44px; color: var(--muted); font-size: 0.86rem; }
.site-footer p { max-width: none; margin: 0 0 8px; }
.footer-links { display: flex; flex-wrap: wrap; gap: 8px 18px; }
.mono { font-family: var(--font-mono); font-size: 0.86em; }
pre { overflow-x: auto; padding: 16px; background: var(--surface); border: 1px solid var(--line); border-radius: var(--radius); font-family: var(--font-mono); font-size: 0.84rem; line-height: 1.6; }
@media (max-width: 860px) {
  .hero { grid-template-columns: 1fr; gap: 44px; }
  .manifest-strip { grid-template-columns: 1fr; gap: 20px; margin-top: 52px; }
  .row { grid-template-columns: 1fr; gap: 8px; }
  .row-actions { justify-content: flex-start; }
  .definition { grid-template-columns: 1fr; gap: 4px; }
  .definition dt { padding-top: 12px; }
  .definition dd { margin-bottom: 0; }
}
@media (max-width: 560px) {
  .site-header { padding: 18px 18px; align-items: flex-start; flex-direction: column; gap: 12px; }
  .wrap { padding: 38px 18px 56px; }
  .site-footer { padding: 22px 18px 36px; }
}
@media (prefers-reduced-motion: reduce) {
  *, *::before, *::after { transition-duration: 0.01ms !important; animation-duration: 0.01ms !important; animation-iteration-count: 1 !important; scroll-behavior: auto !important; }
}
"#;

const SCRIPT: &str = r#"(() => {
  const buttons = document.querySelectorAll("[data-copy]");
  for (const button of buttons) {
    button.addEventListener("click", async () => {
      const address = button.getAttribute("data-copy");
      const label = button.textContent;
      if (!address) return;
      try {
        await navigator.clipboard.writeText(address);
        button.textContent = "Copied";
        button.classList.add("copied");
        window.setTimeout(() => {
          button.textContent = label;
          button.classList.remove("copied");
        }, 1800);
      } catch (error) {
        button.textContent = "Select the address to copy it";
      }
    });
  }
})();
"#;

fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

fn page(title: &str, active: &str, body: &str) -> String {
    let links = [
        ("home", "/", "Home"),
        ("download", "/download", "Download"),
        ("docs", "/docs", "Docs"),
        ("versions", "/versions", "Versions"),
        ("status", "/status", "Status"),
    ];
    let mut nav = String::new();
    for (id, href, label) in links {
        if id == active {
            nav.push_str(&format!(
                r#"<a class="nav-link active" href="{href}" aria-current="page">{label}</a>"#
            ));
        } else {
            nav.push_str(&format!(r#"<a class="nav-link" href="{href}">{label}</a>"#));
        }
    }
    PAGE.replace("{{title}}", escape_html(title).as_str())
        .replace("{{nav}}", nav.as_str())
        .replace("{{body}}", body)
}

fn html(body: String) -> Html<String> {
    Html(body)
}

fn asset(content_type: &'static str, body: &'static str) -> Response {
    Response::builder()
        .status(200)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CACHE_CONTROL, "public, max-age=3600")
        .header("X-Content-Type-Options", "nosniff")
        .body(Body::from(body))
        .expect("the static response can be built")
}

pub async fn style() -> Response {
    asset("text/css; charset=utf-8", STYLE)
}

pub async fn script() -> Response {
    asset("text/javascript; charset=utf-8", SCRIPT)
}

/// The answer for an address that is not one of the pages. A browser route is
/// the site's own shell with its navigation, so a mistyped link still has a
/// way back; an `/api` path is the same JSON refusal every other API error
/// uses, because a tool reading the API cannot read an HTML page.
pub async fn not_found(OriginalUri(uri): OriginalUri) -> Response {
    let path = uri.path();
    if path == "/api" || path.starts_with("/api/") {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({
                "error": "not_found",
                "message": format!("no API route is named {path}"),
            })),
        )
            .into_response();
    }
    let body = format!(
        r#"<div class="wrap">
  <section>
    <p class="kicker">404</p>
    <h1>Page not found</h1>
    <p class="lede">No page is named <code class="mono">{}</code>.</p>
    <div class="actions">
      <a class="primary" href="/">Home</a>
      <a class="quiet" href="/download">Download</a>
    </div>
  </section>
</div>"#,
        escape_html(path)
    );
    (StatusCode::NOT_FOUND, html(page("Page not found — Nebula", "", &body))).into_response()
}

pub async fn home() -> Html<String> {
    let body = r#"<div class="wrap">
  <section class="hero">
    <div>
      <p class="kicker">For Minecraft 1.8.9 on Windows x64</p>
      <h1>One installer.<br>Three moving parts.</h1>
      <p class="lede">Nebula Installer puts the launcher on your machine. The launcher prepares Java 25, Stein Loader and the game from your own copy of Minecraft. Stein Bridge, Stein Loader and Stein GFX stay out of your mods folder.</p>
      <div class="actions">
        <a class="primary" href="/download">Download the installer</a>
        <a class="quiet" href="/docs">Read the file layout</a>
      </div>
    </div>
    <div>
      <p class="chain-caption">What happens after you press Install</p>
      <ol class="chain">
        <li>
          <span class="count">01</span>
          <strong>Installer writes the launcher</strong>
          <span class="chain-copy">NebulaInstaller.exe and its record. It does not install the client, Java or Minecraft.</span>
        </li>
        <li>
          <span class="count">02</span>
          <strong>Launcher prepares the game</strong>
          <span class="chain-copy">It runs Stein's official installer, which patches your own 1.8.9.jar and writes <code class="mono">versions/1.8.9-SteinLoader/</code> with Java 25 and LWJGL 3.</span>
        </li>
        <li>
          <span class="count">03</span>
          <strong>Launcher embeds Nebula Client</strong>
          <span class="chain-copy">The published <code class="mono">NebulaClient.steinmod</code> is installed inside the Stein version at <code class="mono">versions/1.8.9-SteinLoader/nebula/</code>, not in <code class="mono">mods/</code>. Its Stein Loader boot is extracted ahead of <code class="mono">steinloader.jar</code>, so the client is a built-in mod, and the game starts on <code class="mono">dev.xavier.stein.bridge.launch.Main</code>.</span>
        </li>
      </ol>
    </div>
  </section>
  <section class="manifest-strip" aria-label="Where Nebula puts its files">
    <div>
      <h2>Embedded in the runtime</h2>
      <p><code class="path">versions/1.8.9-SteinLoader/nebula/NebulaClient.jar</code> is the embedded client an update replaces. Nothing is written to <code class="mono">mods/</code>.</p>
    </div>
    <div>
      <h2>The Stein version</h2>
      <p><code class="path">versions/1.8.9-SteinLoader/</code> holds the patched game, its profile, Java 25, Nebula Client and its extracted Stein Loader boot. Every mod in <code class="mono">mods/</code> belongs to you.</p>
    </div>
    <div>
      <h2>Your worlds</h2>
      <p><code class="path">saves/</code>, <code class="path">screenshots/</code> and <code class="path">config/nebula/</code> are never in an update.</p>
    </div>
  </section>
</div>"#;
    html(page("Nebula — Minecraft 1.8.9 on Stein Loader", "home", body))
}

pub async fn download() -> Html<String> {
    let body = r#"<div class="wrap">
  <div class="page-head">
    <h1>Download Nebula</h1>
    <p class="lede">Start with the installer. It is the only file you need to download by hand; everything after it is verified and installed by the launcher.</p>
  </div>
  <section aria-label="Downloads">
    <div class="rows">
      <div class="row">
        <div>
          <span class="name">Nebula Installer</span>
          <p class="meta">Windows 10 and 11, x64. Needs no Java on the machine.</p>
        </div>
        <p>Writes <code class="mono">Nebula.exe</code> and its installation record, and creates the shortcut.</p>
        <div class="row-actions">
          <a class="primary" href="/installer/stable/NebulaInstaller.exe">Download installer</a>
          <a class="quiet" href="/installer/stable/NebulaInstaller.exe.sha256">SHA-256</a>
        </div>
      </div>
      <div class="row">
        <div>
          <span class="name">Nebula Launcher</span>
          <p class="meta">The C++20 launcher. Prepared by the installer.</p>
        </div>
        <p>The signed manifest names the launcher package. It also prepares Stein Loader, Java 25 and Minecraft 1.8.9.</p>
        <div class="row-actions">
          <a class="button" href="/launcher/stable/launcher-manifest.json">Signed manifest</a>
          <button class="copy" type="button" data-copy="/launcher/stable/launcher-manifest.json">Copy manifest address</button>
        </div>
      </div>
      <div class="row">
        <div>
          <span class="name">Nebula Client</span>
          <p class="meta">Stein Loader mod for Minecraft 1.8.9. Installed by the launcher inside the Stein runtime.</p>
        </div>
        <p><code class="mono">NebulaClient.steinmod</code> is embedded in <code class="mono">versions/1.8.9-SteinLoader/nebula/</code> by the launcher. Its signed manifest carries the SHA-256.</p>
        <div class="row-actions">
          <a class="primary" href="/client/stable/NebulaClient.steinmod">Download mod</a>
          <a class="button" href="/client/stable/client-manifest.json">Signed manifest</a>
          <button class="copy" type="button" data-copy="/client/stable/client-manifest.json">Copy manifest address</button>
        </div>
      </div>
      <div class="row">
        <div>
          <span class="name">Installer updates</span>
          <p class="meta">JSON description of the published installer.</p>
        </div>
        <p>Used by an installed installer to answer whether a newer build exists. Its URLs and checksums are checked before a download starts.</p>
        <div class="row-actions">
          <a class="button" href="/installer/stable/installer-info.json">installer-info.json</a>
        </div>
      </div>
    </div>
  </section>
  <section class="section">
    <h2>Before you install</h2>
    <p>Nebula supports Windows 10 x64 and Windows 11 x64. It is tested on Windows 11 x64 only. Windows 10 x86 is not supported.</p>
    <p>You need Minecraft Java Edition 1.8.9 installed once in the official launcher. Nebula patches the game jar on your own machine and never redistributes it.</p>
    <p>Nebula checks the SHA-256 of every package against the signed manifest before writing it. The launcher verifies the manifest with its embedded Ed25519 key, and the installer verifies the launcher's manifest with its own.</p>
  </section>
</div>"#;
    html(page("Download — Nebula", "download", body))
}

pub async fn docs() -> Html<String> {
    let body = r#"<div class="wrap">
  <div class="page-head">
    <h1>Documentation</h1>
    <p class="lede">The public routes, the versioned API and the files Nebula writes. Nothing here names a private repository, a token or an internal address.</p>
  </div>
  <section class="section">
    <h2>Distribution routes</h2>
    <p>These are the addresses Nebula Installer and Nebula Launcher already read. Only a manifest, the installer executable and its checksum, and the packaged components are published. Package requests preserve Range.</p>
    <dl class="definition">
      <dt>GET /installer/stable/NebulaInstaller.exe</dt>
      <dd>The Windows x64 installer, streamed from its GitHub release.</dd>
      <dt>GET /installer/stable/NebulaInstaller.exe.sha256</dt>
      <dd>The installer's SHA-256 in sha256sum form.</dd>
      <dt>GET /installer/stable/installer-info.json</dt>
      <dd>The installer update description: name, version, channel, download address, checksum address and notes.</dd>
      <dt>GET /launcher/stable/launcher-manifest.json</dt>
      <dd>The launcher's signed manifest, served byte for byte.</dd>
      <dt>GET /launcher/stable/nebula-launcher-{version}.zip</dt>
      <dd>The launcher package the manifest names.</dd>
      <dt>GET /client/stable/client-manifest.json</dt>
      <dd>The client's signed manifest, served byte for byte.</dd>
      <dt>GET /client/stable/NebulaClient.steinmod</dt>
      <dd>The Nebula Client Stein mod, installed by the launcher.</dd>
    </dl>
  </section>
  <section class="section">
    <h2>Versioned API</h2>
    <p>Every address below is under <code class="mono">/api/v1</code>. Answers are JSON. Refusals carry an <code class="mono">error</code> code and a sentence.</p>
    <dl class="definition">
      <dt>GET /api/v1/health</dt>
      <dd>Service status, version and public base addresses. No token or repository configuration.</dd>
      <dt>GET /api/v1/components</dt>
      <dd>The latest release of the installer, launcher and client, with public asset addresses and download counts.</dd>
      <dt>GET /api/v1/components/{component}</dt>
      <dd>One component, where component is installer, launcher or client.</dd>
      <dt>GET /api/v1/components/{component}/releases</dt>
      <dd>The ten most recent releases of one component.</dd>
      <dt>GET /api/v1/versions</dt>
      <dd>The same release list as components, named for tools that look for versions.</dd>
      <dt>GET /api/v1/stats</dt>
      <dd>Download counts of the published assets of each latest release.</dd>
      <dt>GET /api</dt>
      <dd>The route index, including the website and distribution paths.</dd>
    </dl>
    <pre>curl https://installer.nebula.xyz.ci/api/v1/components
curl https://installer.nebula.xyz.ci/api/v1/stats
curl -I https://installer.nebula.xyz.ci/client/stable/NebulaClient.steinmod</pre>
  </section>
  <section class="section">
    <h2>The launcher's record</h2>
    <p><code class="mono">Nebula.Launcher</code> writes what it installed to <code class="mono">&lt;gamedir&gt;/.nebula/client.json</code>. The client reads it to compare its own file with the installation. A client update replaces <code class="mono">versions/1.8.9-SteinLoader/nebula/NebulaClient.jar</code>, its <code class="mono">boot/</code> and this record, and nothing else; <code class="mono">mods/</code> belongs to you.</p>
    <pre>versions/1.8.9-SteinLoader/1.8.9-SteinLoader.json   Stein version profile
versions/1.8.9-SteinLoader/1.8.9-SteinLoader.jar    patched Minecraft 1.8.9
versions/1.8.9-SteinLoader/nebula/NebulaClient.jar   embedded Nebula Client
versions/1.8.9-SteinLoader/nebula/boot/                  its Stein Loader boot
versions/1.8.9-SteinLoader/runtime/                  Java 25, kept with the version
libraries/dev/xavier/stein/                           Stein Bridge and Stein Loader
libraries/                                            LWJGL 3 and the game's libraries
assets/                                               the game's assets</pre>
  </section>
  <section class="section">
    <h2>Checking a download</h2>
    <p>A manifest is verified with the Ed25519 key embedded in the installer or launcher. The package is then checked against the SHA-256 the signed manifest carries. A manifest whose signature, component, key or channel does not match is refused.</p>
    <p>The download server never stores or re-signs a package: it streams the bytes from GitHub Releases. Range is forwarded, so an interrupted download resumes from where it stopped.</p>
  </section>
</div>"#;
    html(page("Documentation — Nebula", "docs", body))
}

fn row_for_release(component: &str, release: &Release) -> String {
    let tag = escape_html(&release.tag_name);
    let date = release
        .published_at
        .as_deref()
        .map(escape_html)
        .unwrap_or_else(|| "date not published".to_string());
    let mut links = String::new();
    if component == "installer" {
        links.push_str(r#"<a href="/installer/stable/installer-info.json">installer-info.json</a>"#);
    } else {
        let manifest = if component == "launcher" {
            "/launcher/stable/launcher-manifest.json"
        } else {
            "/client/stable/client-manifest.json"
        };
        links.push_str(&format!(
            r#"<a href="{manifest}">Signed manifest</a>"#
        ));
        if let Some(name) = release
            .assets
            .iter()
            .map(|asset| asset.name.as_str())
            .find(|name| *name == "NebulaClient.steinmod")
        {
            links.push_str(&format!(
                r#"<a href="/client/stable/{}">{}</a>"#,
                escape_html(name),
                escape_html(name)
            ));
        }
    }
    format!(
        r#"<div class="release"><h3>{tag}</h3><p>Published {date}</p><div class="release-links">{links}</div></div>"#
    )
}

pub async fn versions(State(state): State<AppState>) -> Html<String> {
    let mut content = String::new();
    let mut unavailable = Vec::new();
    for component in &state.config.components {
        match state.github.releases(&component.repo, 10).await {
            Ok(releases) if !releases.is_empty() => {
                content.push_str(&format!("<h2>{}</h2>", escape_html(component.id)));
                for release in &releases {
                    content.push_str(&row_for_release(component.id, release));
                }
            }
            Ok(_) => {
                content.push_str(&format!(
                    "<div class=\"release\"><h3>{}</h3><p>No releases are published yet.</p></div>",
                    escape_html(component.id)
                ));
            }
            Err(_) => unavailable.push(component.id),
        }
    }
    let mut notice = String::new();
    if !unavailable.is_empty() {
        notice = format!(
            r#"<p class="notice">The release history for {} could not be read from GitHub right now. The download routes still work.</p>"#,
            escape_html(&unavailable.join(", "))
        );
    }
    let body = format!(
        r#"<div class="wrap">
  <div class="page-head">
    <h1>Versions</h1>
    <p class="lede">Every published release, newest first. The installer, launcher and client release on their own tags and never wait for one another.</p>
  </div>
  {notice}
  <section class="section" aria-label="Published releases">{content}</section>
</div>"#
    );
    html(page("Versions — Nebula", "versions", &body))
}

pub async fn status(State(state): State<AppState>) -> Html<String> {
    let base = escape_html(&state.config.public_base_url);
    let site = escape_html(&state.config.site_url);
    let version = escape_html(&state.config.installer_version);
    let body = format!(
        r#"<div class="wrap">
  <div class="page-head">
    <h1>Service status</h1>
    <p class="lede">This server answers the website and the release routes. The probe is public and never includes a token or repository setting.</p>
  </div>
  <section class="section">
    <dl class="definition">
      <dt>GET /healthz</dt>
      <dd><a href="/healthz">/healthz</a> answers with status ok, the service version and the components it publishes.</dd>
      <dt>Public base</dt>
      <dd><code class="mono">{base}</code></dd>
      <dt>Website</dt>
      <dd><code class="mono">{site}</code></dd>
      <dt>Installer version</dt>
      <dd><code class="mono">{version}</code></dd>
    </dl>
    <p class="callout">Release availability is GitHub's. <a href="/versions">Versions</a> lists what can be read right now, and every distribution route reports a missing release as a JSON 404 instead of an empty file.</p>
  </section>
</div>"#
    );
    html(page("Service status — Nebula", "status", &body))
}

#[cfg(test)]
mod tests {
    use super::escape_html;

    #[test]
    fn github_text_is_escaped_before_it_enters_a_page() {
        assert_eq!(
            escape_html("launcher-<next> & \"friends\""),
            "launcher-&lt;next&gt; &amp; &quot;friends&quot;"
        );
        assert_eq!(escape_html("it's"), "it&#39;s");
        assert_eq!(escape_html("Nebula 1.8.9"), "Nebula 1.8.9");
    }
}
