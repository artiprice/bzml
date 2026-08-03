# Releasing BZML

BZML uses [Semantic Versioning](https://semver.org): `MAJOR.MINOR.PATCH`.
Git tags are the single source of truth for a release and **must** be `v` + the SemVer
(e.g. `v1.4.2`, or a pre-release like `v1.4.2-rc.1`).

## The one invariant

**The git tag version must equal `Cargo.toml`'s `version`.** The `release.yml` workflow fails the
release if they differ, so a mislabeled release can never be published. Always bump `Cargo.toml`
(and `Cargo.lock`) *before* tagging.

## Cutting a release

1. Update `Cargo.toml` `version` to the new `X.Y.Z`.
2. Move the relevant notes from `## [Unreleased]` into a new `## [X.Y.Z] - YYYY-MM-DD` section in
   `CHANGELOG.md`.
3. Commit: `chore(release): vX.Y.Z`.
4. Tag and push:
   ```bash
   git tag -a vX.Y.Z -m "BZML vX.Y.Z"
   git push origin main --follow-tags
   ```

Or use the helper, which does steps 1, 3 and 4 for you (edit the CHANGELOG first):

```bash
./scripts/release.sh 1.4.2
```

## What the tag triggers

Pushing `vX.Y.Z` runs three workflows:

- **release.yml** — validates the tag is valid SemVer and matches `Cargo.toml`, marks pre-releases
  (any tag with a `-suffix`) as GitHub pre-releases, and creates the Release using the matching
  `CHANGELOG.md` section as the body.
- **build.yml** — builds the Linux/macOS/Windows binaries, attaches their ZIPs to the tag's Release,
  and publishes Docker images.
- **ci.yml** — the usual fmt/clippy/test gate.

## Docker tags produced

| Trigger                     | Tags pushed to Docker Hub                                  |
| --------------------------- | --------------------------------------------------------- |
| Stable tag `v1.4.2`         | `1.4.2`, `1.4`, `1`, `latest`                             |
| Pre-release `v1.4.2-rc.1`   | `1.4.2-rc.1` only (never moves `latest`)                  |
| Push to `main` (untagged)   | `edge` (rolling)                                          |

So consumers can pin `:1` (latest 1.x), `:1.4` (latest 1.4.x), `:1.4.2` (immutable), or track
`:latest` / `:edge`.

## Required repository secrets

- `DOCKERHUB_USERNAME`, `DOCKERHUB_TOKEN` — for pushing images.
- `B2_MASTER_KEY_ID`, `B2_MASTER_APPLICATION_KEY` — only for the Terraform workflow's apply step.
`GITHUB_TOKEN` is provided automatically.
