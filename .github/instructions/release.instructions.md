---
title: Crates and releases
applyTo: "**/Cargo.toml,release-plz.toml,.github/workflows/release-plz.yml,**/CHANGELOG.md"
summary: Crate metadata, a version for each crate, deny policy, release-plz and trusted publishing.
---

# Crates and releases

- Versions use SemVer 2.0, as Cargo interprets it. Pre-releases (`-rc.1`) are permitted.
  Build metadata (`+...`) is not permitted.
- Write a changelog entry under `[Unreleased]` for every user-visible change; mark breaking
  ones `[**breaking**]`. Do not bump versions by hand: release-plz does that. On release it
  turns the `[Unreleased]` heading into the version.
- Every publishable crate has `description`, `license`, `repository`, `readme`, `keywords`
  (5 or fewer) and `categories` (valid crates.io slugs). Every publishable crate also
  declares `rust-version`. Crates that you do not publish have `publish = false`.
- `ssd1306-commands` and `ssd1306-ng` release together by design: one workspace version,
  one `version_group` in `release-plz.toml`. The main crate `ssd1306-ng` is tagged `vX.Y.Z`
  (old Release links depend on it); `ssd1306-commands` is tagged
  `ssd1306-commands-vX.Y.Z`. Set `git_tag_name` explicitly on every released `[[package]]`.
- New dependencies must pass `cargo deny check`. They must have allowed licenses and no
  advisories. They must not come from git or from an unknown registry. Path dependencies of
  publishable crates have a `version`.
- `rust-version` is a signal, not a contract. You can raise it if this helps a dependency or
  a feature. A raise needs a minor release and a changelog note. Never raise it in a patch
  release.
- release-plz runs in git-only mode. It creates the tag and the GitHub Release.
  `publish-crates-io.yml` maps `v*` to `ssd1306-ng` and `ssd1306-commands-v*` to
  `ssd1306-commands`, publishes from the tag in the `crates-io` environment. It uses
  trusted publishing (`id-token: write`, no `CARGO_REGISTRY_TOKEN`). Keep this setup.
- The imperative verb in each commit subject sets only the bump (`release-plz.toml`).
  release-plz adds no changelog entries: its changelog body renders only the version heading.
  In 0.x, an addition is a patch bump and a breaking change is a minor bump. A
  `custom_major_increment_regex` on a 0.x crate is a bug. It moves the crate to 1.0.0. If a
  subject hides a feature behind "Update ...", it gets no minor bump. Flag it.
