# Changelog

Notable changes, newest first. This project follows
[semantic versioning](https://semver.org): while below 1.0, a minor bump
may break things and a patch bump will not.

## Unreleased

Nothing yet.

## 0.1.0 — unreleased

First release.

### Generating

- `cratelier new` generates a project from a profile, staged in memory and
  written only if the whole profile ran — a failure never leaves a
  half-generated directory behind. `--dry-run` takes the identical path;
  `--into-existing` adopts a profile in a repository that already has
  files.
- Missing variables are prompted for when a terminal is attached, with
  each answer validated as it is given. Piped or in CI, the command fails
  listing everything that was missing.

### Keeping a project current

- `cratelier update` takes template-owned files back from the profile as it
  improves. A profile declares what it manages; everything else it
  generated belongs to the project. Nothing is ever deleted, and a seeded
  file the project removed is not restored.
- `cratelier verify` checks a project still has what its profile requires.
- `cratelier diff-template` reports every difference from a fresh
  generation.
- `cratelier doctor` reports on a project's profile, chain, and files.

### Profiles

- Rust: `base`, `cli`, `daemon`, `public-lib`, `no-std-lib`.
- Python: `base`, `lib`, `cli`.
- Every one is checked in CI by generating it and running the generated
  project's own format, lint, and test steps.

### Authoring

- Profiles are a `profile.toml` and a Rhai script. `extends` and
  `call_parent` let profiles share a parent rather than duplicate it.
- Scripts have no ambient filesystem, network, or process access, cannot
  write outside the project they are generating, and get a standard library
  for licences, `.gitignore`s, and templating.
- `cratelier profile validate` checks a profile generates what it promises,
  and `--digest` gives it the content digest a registry records.

### Publishing

- The registry index format is specified and the client implemented:
  `cratelier search` finds published profiles, namespaced
  `@owner/language/name`.
- Fetching published profiles and the trust gate that gates running them
  are **not** implemented yet.
