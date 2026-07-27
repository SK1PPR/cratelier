# cratelier

Generate and verify opinionated, scriptable repository baselines.

```sh
cratelier new my-tool --profile rust/cli
cd my-tool && cargo test
```

That produces a complete Cargo workspace — manifest, binary crate with
tests, dual licences, CONTRIBUTING, SECURITY, architecture notes, an ADR
log, a CI workflow with an MSRV job, and a `.gitignore` — which compiles,
lints clean under `clippy -D warnings`, and passes the workflow it ships
with. Every profile in this repository is checked that way on every commit.

## Why it is not a file-copying template

A profile describes a starting project as a *script*, not a directory to
copy. Three things follow that a copied tree cannot do:

**Profiles share.** `rust/base` holds everything every Rust project gets;
`rust/cli`, `rust/daemon`, `rust/public-lib`, and `rust/no-std-lib` extend
it and are a few dozen lines each. Fixing the CI workflow once fixes it for
all four.

**Profiles decide.** A `[lib]` target rather than a `[[bin]]`, resolver v2
for an older edition, a distribution name with hyphens and a module name
with underscores. Those are `if` statements, not four copies of a file
tree.

**Projects do not rot.** A profile declares which files it keeps owning —
CI workflows, licences, `.gitignore` — and `cratelier update` takes those
back as the profile improves. Everything else it generated is yours after
the first write, and update will not touch it.

## Install

```sh
brew install SK1PPR/cratelier/cratelier
```

Or, with a Rust toolchain:

```sh
cargo install cratelier
```

## Commands

| Command | |
|---|---|
| `cratelier new <name> --profile <ref>` | Generate a project |
| `cratelier update` | Take template-owned files back from the profile |
| `cratelier verify` | Does this project still have what its profile requires? |
| `cratelier diff-template` | How has this project diverged from its template? |
| `cratelier doctor` | One report on a generated project |
| `cratelier profile list` | The profiles built into this binary |
| `cratelier profile validate` | Check a profile generates what it promises |
| `cratelier search <query>` | Find published profiles |

Every command runs once and exits. The only thing cratelier ever asks for
is a variable value during `new`, when a profile needs one you did not
supply — and only with a terminal attached. Piped or in CI it fails with
the full list of what was missing instead.

Full reference: [docs/commands.md](docs/commands.md).

## Profiles

| Reference | Generates |
|---|---|
| `rust/cli` | A single-binary Cargo workspace |
| `rust/daemon` | A service, with a systemd unit and an operations runbook |
| `rust/public-lib` | A crates.io-ready library, with a release workflow and checklist |
| `rust/no-std-lib` | A `no_std` library, with feature layering and a bare-metal CI job |
| `python/lib` | An importable package: `src/` layout, ruff, pytest, typed |
| `python/cli` | The above plus a console-script entry point |

`rust/base` and `python/base` hold what every project in their ecosystem
gets; the rest extend one of them.

## Writing a profile

Two files: a `profile.toml` declaring what it accepts and what it promises
to produce, and a `.rhai` script that produces it.

```rhai
fn generate(vars) {
    write_file("README.md", `# ${vars.project_name}`);
    write_dual_license(`The ${vars.project_name} authors`);
    write_gitignore("rust");
}
```

Scripts get no ambient filesystem, network, or process access — only the
host functions cratelier registers, including a standard library for the
parts every project needs. Writes are staged until the hook returns, so a
script that fails leaves nothing behind, and a path that would escape the
project is refused outright.

```sh
cratelier profile validate ./my-profile --digest
```

That runs the profile against synthesised inputs and tells you if it
promised a file it never writes. It is also what the registry runs on
submission.

See [docs/writing-profiles.md](docs/writing-profiles.md) — including the
Rhai string rules, which are where profiles actually go wrong.

## Publishing profiles

Profiles live in Git repositories. `cratelier.khushal.net` serves a
metadata index that makes them findable: a repository, a pinned commit, a
path, and the digest the profile must hash to. It never serves profile
contents, so a compromised index can misdirect but cannot silently change
a profile you already trust.

Published profiles are namespaced `@owner/language/name`, which is what
stops one shadowing a built-in. To publish one, open a pull request against
[`registry/`](registry/README.md); CI clones your repository at the commit
you pinned, validates the profile, and reproduces its digest before
accepting it. Nothing is taken on the publisher's word.

See [docs/registry.md](docs/registry.md) for the format and the reasoning.

*Status: the index format and the client are implemented; fetching a
published profile and the trust gate that guards it are not.*

## Crates

| | |
|---|---|
| [`cratelier`](crates/cratelier-cli) | The binary |
| [`cratelier-core`](crates/cratelier-core) | Profile model and generation engine. No CLI, no direct I/O |
| [`cratelier-source`](crates/cratelier-source) | Profile resolution, and the built-in profiles |
| [`cratelier-registry`](crates/cratelier-registry) | Builds the published-profile index. Not published |

The split is a trust boundary: everything risky — network access,
arbitrary paths, deciding whether something fetched from elsewhere can be
believed — lives in `cratelier-source`, so it is obvious in review when a
change touches it.

## Documentation

| | |
|---|---|
| [docs/commands.md](docs/commands.md) | What each command is for |
| [docs/writing-profiles.md](docs/writing-profiles.md) | Authoring a profile |
| [docs/registry.md](docs/registry.md) | The publishing format |
| [docs/adr/](docs/adr/) | Decisions, and what they cost |
| [docs/ROADMAP.md](docs/ROADMAP.md) | How the engine got here |
| [docs/releasing.md](docs/releasing.md) | Cutting a release, for maintainers |

## Contributing

```sh
cargo test --workspace
cargo clippy --all-targets --all-features -- -D warnings
cargo run -p cratelier -- profile validate --all
```

The last one matters: a profile that promises a file it does not write
would generate broken projects for everyone who used it.

## License

Dual-licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option. Unless you state otherwise, any contribution you
intentionally submit for inclusion in this work shall be dual licensed as
above, without any additional terms or conditions.
