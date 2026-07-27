# cratelier

Generate and verify opinionated, scriptable repository baselines.

A profile describes a whole starting project — manifests, licences,
governance files, CI, docs, and source — as a script rather than as a
directory to copy. That is what lets four Rust profiles share one parent
instead of four near-identical file trees, and what lets a profile decide
things a copied tree cannot: a `[lib]` target instead of a `[[bin]]`, an
older resolver for an older edition.

```sh
cratelier new my-tool --profile rust/cli
cd my-tool && cargo test
```

The result compiles, lints clean under `clippy -D warnings`, and passes the
CI workflow it ships with — that is checked in this repository's own CI for
every profile, on every commit.

## Install

```sh
brew install SK1PPR/cratelier/cratelier
```

Or, with a Rust toolchain:

```sh
cargo install --path crates/cratelier-cli
```

## Commands

| Command | What it does |
|---|---|
| `cratelier new <name> --profile <ref>` | Generate a project |
| `cratelier profile list` | The profiles built into this binary |
| `cratelier profile validate --all` | Check profiles generate what they promise |
| `cratelier search <query>` | Find published profiles |
| `cratelier update` | Take template-owned files back from the profile |
| `cratelier verify` | Does this project still have what its profile requires? |
| `cratelier diff-template` | How has this project diverged from its template? |
| `cratelier doctor` | One report on a generated project |

`new` stages everything in memory and only touches disk if the whole
profile ran, so a failure never leaves half a project behind. `--dry-run`
takes the identical path and writes nothing; `--into-existing` adopts a
profile in a repository that already has files, writing only what is
missing.

Every command runs once and exits. The only thing cratelier ever asks for
is a variable value during `new`, when a profile needs one you did not
supply — and only with a terminal attached. Piped, scripted, or in CI it
fails with the full list of what was missing instead. `--yes` forces that
behaviour anywhere.

`update` is what keeps a project from drifting away from its baseline. A
profile declares which files it keeps owning — CI workflows, licences,
`.gitignore` — and those track the profile as it improves. Everything else
it generated is yours after the first write, and `update` will not touch
it. Nothing is ever deleted.

## Profiles

| Reference | Generates |
|---|---|
| `rust/cli` | A single-binary Cargo workspace |
| `rust/daemon` | A service, with a systemd unit and an operations runbook |
| `rust/public-lib` | A crates.io-ready library, with a release workflow |
| `rust/no-std-lib` | A `no_std` library, with a bare-metal CI job |
| `python/lib` | An importable package, `src/` layout, ruff and pytest |
| `python/cli` | The above plus a console-script entry point |

`rust/base` and `python/base` hold what every project in their ecosystem
gets. The others extend one of them and add only what differs.

## Writing a profile

A profile is two files: `profile.toml` declaring its variables and what it
promises to produce, and a `.rhai` script that produces it. Scripts get no
ambient filesystem, network, or process access — only the host functions
cratelier registers, including a standard library for the parts every
project needs:

```rhai
fn generate(vars) {
    write_file("README.md", `# ${vars.project_name}`);
    write_dual_license(`The ${vars.project_name} authors`);
    write_gitignore("rust");
}
```

Check it before you publish it:

```sh
cratelier profile validate ./my-profile --digest
```

## Documentation

- [`docs/PLAN.md`](docs/PLAN.md) — the live plan, and what is done
- [`docs/ROADMAP.md`](docs/ROADMAP.md) — how the engine got here
- [`docs/registry.md`](docs/registry.md) — the publishing format
- [`docs/adr/`](docs/adr/) — decisions, and what they cost

## License

Dual-licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.
