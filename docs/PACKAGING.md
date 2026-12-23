# Packaging

CI (`.github/workflows/ci.yml`) builds + tests on macOS, Windows and
Linux and uploads a `FantasyGenerator-<os>` artifact per OS containing
the release binary, `assets/` (ARE sample + fonts), README and LICENSE.

Not yet: signed/notarised macOS .app/.dmg, Windows installer (MSI/NSIS),
auto-update. Those need signing certificates; until then the artifact
binary is the distribution. On macOS first launch may need
right-click → Open (unsigned). The binary is self-contained except for
system GUI libraries (X11/Wayland on Linux).
