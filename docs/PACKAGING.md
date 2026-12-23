# Packaging

Version 0.14.0 (pass 14). Pure Rust + egui; the binary embeds the
ARE sample and both fonts, so it runs standalone — `assets/` in the
artifact is for reference/reuse, not a runtime requirement.

CI (`.github/workflows/ci.yml`) builds + tests on macOS, Windows and
Linux and uploads a `FantasyGenerator-<os>` artifact per OS containing
the release binary, `assets/` (ARE sample + fonts + font licences),
README and LICENSE. CI has not run yet: the Map-generator repo must
be selected in the Muse GitHub App before the first push, so
Mac/Windows runtime is still unverified — Linux/Xvfb is the tested
platform.

Not yet: signed/notarised macOS .app/.dmg, Windows installer (MSI/NSIS),
auto-update. Those need signing certificates; until then the artifact
binary is the distribution. On macOS first launch may need
right-click → Open (unsigned). The binary is self-contained except for
system GUI libraries (X11/Wayland on Linux).

Release checklist (once push works):
1. `cargo test` green + `--check assets/ARE.map`
2. Bump `version` in Cargo.toml, update README status line
3. Push; watch CI artifacts for macOS/Windows/Linux
4. Smoke-test each artifact: ARE loads, paint a border, save, reload
   the saved file in Azgaar
