# Third-party notices

Nebula Server is licensed under the Apache License 2.0 (see `LICENSE`).

The following crates are used as dependencies and are not modified copies. Each is
distributed under its own licence; the authoritative licence text is in each
crate's published package and repository.

| Crate | Licence |
| --- | --- |
| axum | MIT |
| futures-util | MIT OR Apache-2.0 |
| reqwest | MIT OR Apache-2.0 |
| serde | MIT OR Apache-2.0 |
| serde_json | MIT OR Apache-2.0 |
| tokio | MIT |
| tower (tests) | MIT |

`reqwest` is built with `rustls-tls`, which uses rustls (Apache-2.0 OR ISC OR MIT)
and its transitive dependencies. `Cargo.lock` records the exact versions and
checksums of every crate built.

Stein Loader, Stein Bridge, Stein GFX, Nebula Launcher, Nebula Installer and
Nebula Client are separate components with their own repositories and licences;
this repository redistributes none of their files. Minecraft is a trademark of
Mojang Synergies AB; Nebula is not an official Minecraft product and is not
approved by or associated with Mojang or Microsoft.
