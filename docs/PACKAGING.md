# Packaging

Version 0.20.0 (pass 20, docs/packaging). Pure Rust + egui; the
binary embeds the ARE sample and both fonts, so it runs standalone —
`assets/` in each package is for reference/reuse, not a runtime
requirement. The only system dependencies are GUI libraries
(X11/Wayland on Linux; none beyond the OS on macOS/Windows).

## What CI produces

CI (`.github/workflows/ci.yml`) tests + release-builds on macOS,
Windows and Linux, runs the headless `--check` on the bundled ARE
sample, then uploads one artifact per OS:

| Artifact | Contents |
|---|---|
| `FantasyGenerator-macOS` | `FantasyGenerator-macOS.zip` containing `FantasyGenerator.app` (binary in `Contents/MacOS`, assets/README/LICENSE in `Contents/Resources`, `Info.plist` version taken from Cargo.toml, min macOS 11) |
| `FantasyGenerator-Windows` | `FantasyGenerator-Windows.zip` containing `FantasyGenerator/fantasy-generator.exe` + assets/README/LICENSE |
| `FantasyGenerator-Linux` | `FantasyGenerator-Linux.tar.gz` containing `FantasyGenerator/fantasy-generator` + assets/README/LICENSE |

Install/run instructions for each platform are in the README
("Install / run"), including the unsigned-app first-launch steps:
macOS right-click → Open, Windows SmartScreen → More info → Run
anyway. The macOS bundle still uses the generic app icon.

## Honest status

CI has not run yet: the Map-generator repo must be selected in the
Muse GitHub App before the first push, so the macOS `.app` and
Windows zip above are **configured but unverified** — Linux/Xvfb is
the tested platform. Treat the first CI run as the real test of
this packaging.

Not yet: code signing / notarisation, `.dmg`, Windows installer
(MSI/NSIS), app icon, auto-update. Those need signing certificates
(and an icon); until then the unsigned bundle/zip is the
distribution.

## Release checklist (once push works)

1. `cargo test` green + `--check assets/ARE.map`
2. Bump `version` in Cargo.toml, update README status line
   (the macOS `Info.plist` version follows Cargo.toml automatically)
3. Push; watch CI artifacts for macOS/Windows/Linux
4. Smoke-test each package: unzip, launch (right-click → Open on
   macOS, Run anyway on Windows), ARE loads, paint a border, save,
   reload the saved file in Azgaar
