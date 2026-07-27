# The cratelier registry

This directory is the registry that `cratelier.khushal.net` serves. It
holds **metadata only** — where each published profile lives, and what its
contents must hash to. It never holds a profile's code.

Profiles live in their authors' own public repositories, normally GitHub.
A client reads this index to learn *where* a profile is, fetches it from
there, verifies the digest, and only then runs it. Compromising this
registry could misdirect someone to a different repository; it could not
silently change a profile they already trust.

- `profiles/` — one TOML file per published profile. What you submit.
- The JSON clients fetch is **generated** from these on merge. Do not edit
  it, and do not commit it.

The wire format is specified in [../docs/registry.md](../docs/registry.md).

## Publishing a profile

1. Put the profile in a public Git repository and push it. Note the commit
   SHA — a full 40-character one; a branch or tag can be moved later, which
   would make the digest check meaningless.

2. Validate it and take its digest:

   ```sh
   cratelier profile validate ./path/to/profile --digest
   ```

3. Add `registry/profiles/<owner>/<language>/<name>.toml`:

   ```toml
   reference = "@yourname/rust/axum-service"
   summary = "An HTTP service built on axum."
   languages = ["rust"]
   tags = ["web", "server"]

   [[versions]]
   version = "0.1.0"
   git = "https://github.com/yourname/cratelier-profiles"
   rev = "1111111111111111111111111111111111111111"
   path = "profiles/rust/axum-service/0.1.0"
   digest = "sha256:..."
   # Declare honestly: this is what a user is shown before running it.
   network = false
   exec = false
   ```

4. Open a pull request. CI checks the submission, clones your repository at
   that exact commit, validates the profile, and recomputes the digest.
   Nothing is accepted on the publisher's word.

## Publishing a new version

Append another `[[versions]]` block. Never edit or remove a published one:
someone has pinned it, and changing what a pinned reference resolves to is
the failure this whole design exists to prevent.

## Rules

- The reference must start with `@owner/`. A reference without one names a
  profile built into the binary, and a published profile must never be able
  to shadow those.
- `rev` is a full commit SHA. Not a branch, not a tag.
- `git` must be `https://`.
- Two submissions may not claim the same reference.

## Checking locally

```sh
cargo run -p cratelier-registry -- check registry/profiles
cargo run -p cratelier-registry -- build registry/profiles ./site
```
