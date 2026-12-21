# Nebula Server API

All endpoints return JSON except the website, its stylesheet and script, and the
streamed distribution files. Refusals use the same shape:

```json
{ "error": "asset_not_found", "message": "no published asset is named notes.txt" }
```

| Status | `error` | When |
| --- | --- | --- |
| 404 | `unknown_component` | The component is not `installer`, `launcher` or `client` |
| 404 | `asset_not_found` | The asset name is not published, or its release does not carry it |
| 404 | `not_found` | GitHub has no release for the component tag |
| 502 | `github_unavailable` | GitHub could not be reached or answered an error |
| 502 | `release_incomplete` | A release lacks its signed manifest, executable, checksum or a valid SHA-256 |
| 500 | `internal` | The response could not be produced |

## `GET /api/v1/components`

```json
{
  "api": "v1",
  "components": [
    {
      "component": "launcher",
      "tag": "launcher-stable",
      "name": "Nebula Launcher 1.0.0",
      "publishedAt": "2026-12-21T12:00:00Z",
      "assets": [
        {
          "name": "launcher-manifest.json",
          "size": 1823,
          "url": "https://installer.nebula.xyz.ci/launcher/stable/launcher-manifest.json",
          "downloadCount": 0
        }
      ],
      "manifest": {
        "name": "launcher-manifest.json",
        "url": "https://installer.nebula.xyz.ci/launcher/stable/launcher-manifest.json",
        "synthesized": false
      }
    }
  ]
}
```

The installer's manifest is synthesized at
`/installer/stable/installer-info.json`; its `"synthesized"` field is `true`.
Only published asset names are listed: a manifest, `nebula-launcher-*.zip`,
`nebula-client-*.zip`, `NebulaClient.steinmod`, `NebulaInstaller.exe` and
`NebulaInstaller.exe.sha256`.

## `GET /api/v1/components/{component}`

The same object as one entry of `components`. Component is `installer`,
`launcher` or `client`.

## `GET /api/v1/components/{component}/releases`

```json
{
  "api": "v1",
  "component": "client",
  "releases": [
    {
      "component": "client",
      "tag": "client-stable",
      "name": "Nebula Client 1.1.0",
      "publishedAt": "2026-12-21T12:00:00Z",
      "assets": [],
      "manifest": {
        "name": "client-manifest.json",
        "url": "https://installer.nebula.xyz.ci/client/stable/client-manifest.json",
        "synthesized": false
      }
    }
  ]
}
```

The ten most recent releases, newest first, from GitHub.

## `GET /api/v1/stats`

```json
{
  "api": "v1",
  "components": [
    {
      "component": "client",
      "tag": "client-stable",
      "downloads": [
        { "asset": "NebulaClient.steinmod", "downloadCount": 42 }
      ],
      "totalDownloads": 42
    }
  ],
  "totalDownloads": 42
}
```

Counts are GitHub's own asset `download_count` values. There is no database.

## `GET /installer/stable/installer-info.json`

```json
{
  "name": "Nebula Installer",
  "version": "1.0.0",
  "channel": "stable",
  "url": "https://installer.nebula.xyz.ci/installer/stable/NebulaInstaller.exe",
  "checksumUrl": "https://installer.nebula.xyz.ci/installer/stable/NebulaInstaller.exe.sha256",
  "size": 1234567,
  "notes": "Nebula Installer 1.0.0"
}
```

Built from the installer release's `NebulaInstaller.exe` and
`NebulaInstaller.exe.sha256`; the checksum file's first 64-hex digest is read
and the digest never comes from anything else.

## Distribution routes

```
GET /installer/stable/NebulaInstaller.exe
GET /installer/stable/NebulaInstaller.exe.sha256
GET /launcher/stable/launcher-manifest.json
GET /launcher/stable/nebula-launcher-{version}.zip
GET /client/stable/client-manifest.json
GET /client/stable/NebulaClient.steinmod
```

These stream the release asset bytes. `Range` is forwarded; `Content-Length`,
`Content-Range`, `ETag`, `Last-Modified` and the content type are preserved.
The signed manifests are never modified: the server does not re-sign or store
them. The asset name is one path segment; separators, `..` and percent escapes
are refused before GitHub is asked.
