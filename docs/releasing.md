# Releasing cratelier

For maintainers. Two distribution channels, one tag.

## Before tagging

1. CI is green on the commit you intend to tag — including the `msrv` and
   `package` jobs, which exist to catch exactly the problems that only
   appear at release time.
2. `cargo package --workspace --locked` passes locally.
3. Versions are bumped in `[workspace.package]`, which all three crates
   inherit, and the bump matches what changed:
   - breaking API change → minor, while below 1.0
   - new API, nothing removed → minor
   - fixes only → patch
4. `CHANGELOG.md` has an entry naming the version.
5. If `format_version` in `cratelier-core::project` changed, say so
   prominently — profiles written for the old one stop parsing.
6. If a profile's `template_version` changed, projects generated from the
   old one keep working: they record the version they used, and
   `cratelier update` resolves that.

## Publishing to crates.io

Order matters — each crate depends on the one before it, and crates.io
will not accept a crate whose dependencies are not yet published.

```sh
cargo publish -p cratelier-core
cargo publish -p cratelier-source
cargo publish -p cratelier
```

Wait for each to be indexed before the next. `cratelier-source` embeds the
`profiles/` directory that lives inside it — if that directory ever moves
back outside the crate, the published package builds here and fails for
everyone who installs it.

A published version cannot be replaced. If one is wrong, yank it and
publish a fixed version:

```sh
cargo yank --version 0.1.0 cratelier
```

## Publishing binaries and the tap

```sh
git tag -a v0.1.0 -m "v0.1.0"
git push origin v0.1.0
```

The release workflow builds macOS (arm64, x86_64) and Linux (x86_64,
arm64), publishes the archives with checksums, renders the Homebrew
formula, and pushes it to the tap.

Prerequisites, once:

- A `homebrew-cratelier` repository under the same owner, with a
  `Formula/` directory. Without it the tap step is skipped rather than
  failing.
- A `HOMEBREW_TAP_TOKEN` repository secret with write access to it. The
  default `GITHUB_TOKEN` is scoped to this repository and cannot push to
  another.

To see what a release would publish without tagging:

```sh
./packaging/homebrew/render-formula.sh 0.1.0 https://github.com/SK1PPR/cratelier ./artifacts
```

The renderer reads the `.sha256` sidecars the build produced rather than
re-hashing the archives: the checksum in the formula has to be the one
Homebrew will compare against what it downloads, and recomputing it would
hide a mismatch instead of surfacing one.

## After

- Install from both channels on a clean machine and generate a project.
  `brew install <owner>/cratelier/cratelier` and `cargo install cratelier`
  exercise different packaging paths, and only one of them is covered by
  CI.
- Check the crates render on docs.rs; a doc build failure there does not
  fail CI.
