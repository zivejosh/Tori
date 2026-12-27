# Releasing

1. Every gate in the plan for this phase has passed on Windows, macOS and Linux.
2. Set the same version in `Cargo.toml` and `ui/package.json`, and move the changelog's "Unreleased" entries under it.
3. Push a tag such as `v0.1.0`. The release workflow builds installers into a draft release and adds `SHA256SUMS`.
4. Install each one on a clean computer before publishing the draft.

## Signing

Keys live in the secrets of a protected GitHub environment called `release`, which should ask a person to approve each run. They are never in the code.

**macOS** needs a paid Apple Developer Program membership. Set `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD` and `APPLE_TEAM_ID`. The workflow then signs and notarizes.

**Windows** signing is not set up. Pick Azure Artifact Signing or SignPath Foundation, then add a `signCommand` under `bundle.windows` in `tauri.conf.json`.

**Linux** has checksums. They are not signed yet.
