# Releasing

1. Set the same version in `Cargo.toml` and `ui/package.json`, and move the changelog's "Unreleased" entries under it. Run `cargo check` so that `Cargo.lock` follows.
2. Push to `main`. To try the installers before there is a release, start the Release workflow by hand from the Actions page; they end up on the page of that run.
3. Push a tag with that version, such as `v0.1.0`. The workflow runs every check except the macOS tests, builds the installers, installs and opens the app on Windows and Linux, and makes a draft release with `SHA256SUMS`.
4. Install each one on a clean computer. Then open the draft on the Releases page and publish it.

The plan asks for every gate of a phase to pass before a release. The 0.1 betas go out before that, by the owner's choice, and say so.

## Signing

Nothing is signed yet. When it is, keep the keys in the secrets of a protected GitHub environment called `release`, which should ask a person to approve each run. They are never in the code.

**macOS** is not built yet. It needs a paid Apple Developer Program membership. Set `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD` and `APPLE_TEAM_ID`. Tauri then signs and notarizes.

**Windows** signing is not set up. Pick Azure Artifact Signing or SignPath Foundation, then add a `signCommand` under `bundle.windows` in `tauri.conf.json`.

**Linux** has checksums. They are not signed yet.
