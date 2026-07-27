# Cratelier implementation roadmap

> Phases 1–10 below are the original plan and are done, as is the Phase
> 11–14 sketch at the bottom: language-agnostic generation, the profile
> standard library, `cratelier update`, and distribution all shipped. What
> remains is fetching published profiles and the trust gate that guards
> them — see [`registry.md`](registry.md).

Each phase ends with a concrete checkpoint — a thing you should actually be
able to run or test, not just code that exists. Don't start a phase until
the previous one's checkpoint is real. `foundry/` (the renamed previous
implementation) is reference-only for behavior/shape, not code to copy
wholesale — the execution model is different now.

---

## Crate boundaries — what goes where

Use this as the rule of thumb any time you're not sure which crate a piece
of code belongs in.

### `cratelier-core`

Everything about *what a profile is and how it runs*, with zero real I/O.
If you're writing tests against it, they should never touch a real file or
a network socket — only `OutputSink`'s in-memory implementation.

- `profile` — `profile.toml` schema, parsing, `extends` reference
  resolution *data* (the string "rust/base@0.1.0" → a lookup key; not the
  actual fetching of that profile, that's source's job)
- `engine` — the Rhai `Engine`, host function registration, hook dispatch
  (`generate`, `verify`, ...), `call_parent()` chain walking
- `fs` — the `OutputSink` trait and its in-memory implementation. The
  real-filesystem implementation also lives here (it's still just an
  `OutputSink` impl with no other logic), but nothing in `core` is allowed
  to reach for `std::fs` directly outside that one impl
- `vars` — project name validation, kebab↔snake transforms, any other
  computed/derived variables

Litmus test: could this function run correctly against a fake in-memory
filesystem with no network, and produce the same result? If yes, it
belongs here.

### `cratelier-source`

Everything about *finding and safely obtaining* a profile before core ever
sees its contents. This is where all the actually risky I/O lives —
network calls, arbitrary paths, cache invalidation — kept physically
separate so it's obvious in review when a change touches the trust
boundary.

- `embedded` — built-in profiles compiled into the binary via
  `include_dir`, same mechanism `foundry` used for its four Rust profiles
- `git` — clone-by-pinned-ref for remote/community templates
- `cache` — local cache directory management, checksum verification
  *before* a fetched profile's `profile.toml` is handed to `core` for
  parsing

Litmus test: does this code make a network call, touch a path the user
didn't explicitly ask for, or decide whether to trust something fetched
from elsewhere? If yes, it belongs here, not in `core`.

### `cratelier-cli`

Everything about *talking to a human in a terminal*. No logic that would
need its own unit test beyond "did we parse these args correctly" — if
you're tempted to write a non-trivial test for something in `main.rs`,
that's usually a sign the logic belongs in `core` or `source` instead and
the CLI should just be calling it.

- argument parsing for `new`, `profile list`, `verify`, `doctor`,
  `diff-template`
- the trust-gate prompt/flag (`--allow-network`, `--allow-exec`,
  interactive confirmation) — the *prompt* lives here, but the actual
  capability check (does this profile's `[script]` table request network
  access) is data `core` already parsed in Phase 1
- wiring: constructing a real-filesystem `OutputSink`, calling into
  `cratelier-source` to resolve a profile reference, calling into
  `cratelier-core` to run generation against it

### Quick reference table

| Question | Crate |
|---|---|
| Parsing `profile.toml` | `core` |
| Running a `.rhai` script's `generate()` hook | `core` |
| Writing a file during generation | `core` (via `OutputSink`) |
| Deciding a project name is invalid | `core` |
| Cloning a git repo for a remote template | `source` |
| Checking a fetched profile's checksum | `source` |
| Caching a previously-fetched template | `source` |
| Parsing `--profile rust/cli@0.1.0` off argv | `cli` |
| Prompting "this template wants network access, allow?" | `cli` |
| Printing `verify` results to stdout | `cli` |

---

## Phase 1 — profile.toml schema

**Where:** `cratelier-core::profile`

Define the deserializable shape, extending what `foundry/profiles/*/profile.toml`
already had:

```
format_version, language, name, template_version
[variables.*]      # same type/required shape as before
[verification]     # required_files list, same as before
extends             # NEW — optional "language/name@version" string
[script]            # NEW — optional { entrypoint, network = false, exec = false }
```

Add `serde` + `toml` to `cratelier-core/Cargo.toml`. Write real `.toml`
fixture files under `cratelier-core/tests/fixtures/` and parse them in tests
— including one with `extends` and `[script]` populated, and one without
(to prove the old shape still parses with the new fields optional).

**Checkpoint:** you can deserialize both an old-style and a new-style
`profile.toml` into the same Rust type, in a test, with no engine and no
Rhai involved yet.

---

## Phase 2 — variable validation (done, landed differently than planned)

**Where:** `cratelier-core::project::types`, not a separate `vars` module —
`FieldType` grew to 7 variants (`KebabCase`, `SnakeCase`,
`ScreamingSnakeCase`, `PascalCase`, `Semver`, `Path`, `Choice`) as the
schema work progressed, so validation became a `validate(variable_name,
kind, value) -> Result<(), ValidationError>` dispatcher over all of them
rather than a single project-name function. `foundry`'s
`validate_project_name` logic (`src/lib.rs:540`) is ported verbatim as the
`KebabCase` case. 18 tests total across `tests/validation.rs` and
`tests/field_type_parsing.rs`.

**Still outstanding from the original Phase 2 scope:** the kebab→snake
`crate_ident` transform was never ported. It doesn't fit the current
`validate` dispatcher (validation checks a value is *conformant*; deriving
`crate_ident` *transforms* a value) — give it its own function when
something actually needs it, likely around Phase 6 when real Rust profiles
start generating `Cargo.toml`/`lib.rs` and need the identifier form of
`project_name`.

---

## Phase 3 — bare Rhai engine spike

**Where:** `cratelier-core::engine`

Add `rhai` to `cratelier-core/Cargo.toml`. Prove the mechanical embedding
model in isolation, no profile/host-function concerns yet:

1. Compile a literal `.rhai` source string containing one function.
2. Call it via `call_fn`.
3. Assert on the returned value.

No `OutputSink`, no host functions, no real profile — this only proves you
can round-trip through Rhai from Rust.

**Checkpoint:** a test compiles an inline Rhai script, calls a named
function in it, and asserts the result — nothing else touches this code
path yet.

---

## Phase 4 — OutputSink abstraction

**Where:** `cratelier-core::fs`

One trait (`write(&mut self, path: &Path, contents: &str)` or similar), two
implementations:
- an in-memory sink (`Vec<(PathBuf, String)>` or a `HashMap`) for tests
- a real-filesystem sink, used later by the CLI

Nothing writes to `std::fs` directly anywhere else in `cratelier-core`.

**Checkpoint:** a test writes two files through the in-memory sink and
asserts both paths+contents are present — still nothing to do with Rhai.

---

## Phase 5 — first host function, first vertical slice

**Done.** `write_file` is registered on the engine and `generate(vars)` runs against an `OutputSink`. Writes are staged and only flushed once the hook returns, so a failing script leaves nothing behind. `tests/generate.rs` is the checkpoint.

**Where:** `cratelier-core::engine`, wired to Phase 4's sink

Register `write_file(path, content)` as a host function on the engine from
Phase 3, backed by an `OutputSink`. Write one throwaway "hello world"
profile — a `.rhai` script whose `generate()` hook calls `write_file` once
— it does not need to be a real Rust project profile yet.

**Checkpoint:** a test parses this throwaway profile's `profile.toml`
(Phase 1), runs its script's `generate()` hook (Phase 3) against an
in-memory sink (Phase 4), and asserts the expected file landed in the sink.
This is the first time all four prior phases work together — the whole
system's shape is now proven, everything after this is filling it in.

---

## Phase 6 — port the real feature surface

**Done.** `profiles/rust/cli/0.1.0` generates a complete workspace. Content is computed in Rhai except for the licence texts and `.gitignore`, which ship as verbatim assets under `files/` and are reached with `asset`/`copy_asset` — the `files/` option the phase left open. The outstanding Phase 2 item, `crate_ident`, landed here as `core::vars` and is exposed to scripts as a host function.

**Where:** new profiles under `profiles/rust/...`, still using the throwaway
script pattern from Phase 5 (no `extends` yet)

Recreate one real profile end-to-end — suggest `rust/cli`, it's the
smallest of the four in `foundry/`. Its script's `generate()` should emit
everything `foundry/profiles/rust/cli/0.1.0/files/` emitted: `Cargo.toml`,
`README.md`, dual `LICENSE-*`, `CONTRIBUTING.md`, `SECURITY.md`,
`docs/architecture.md`, `docs/adr/README.md`, `.github/workflows/ci.yml`,
`.cratelier/project.toml`, `crates/{project_name}/...`. File *contents* can
be Rhai string templates calling `write_file` directly, or you can keep a
`files/` static-content directory alongside the script and have the script
decide which files to copy verbatim vs. compute — your call, not decided
yet.

**Checkpoint:** running generation for `rust/cli` produces a directory tree
identical (or intentionally improved) to what `foundry`'s old CLI-only
`interpolate()` path produced. Diff them.

---

## Phase 7 — extends / call_parent

**Done.** Chains are dispatched root-first with late binding by hook name; `call_parent(vars)` delegates to the nearest ancestor defining the same hook, and the vars a child passes up are how it configures its parent. `rust/base` now holds everything shared and `rust/cli`, `rust/daemon`, `rust/public-lib`, and `rust/no-std-lib` are a few dozen lines each. All four generate projects that pass `cargo fmt --check`, `cargo clippy -D warnings`, and their own tests.

**Where:** `cratelier-core::engine`

Implement `extends` resolution: when a profile declares
`extends = "rust/base@0.1.0"`, load both scripts; a hook call checks the
child first, falls back to the parent's version of that hook if the child
doesn't define it. Add a `call_parent()` host function, usable only from
inside a hook that has a parent, so a child can extend rather than fully
replace a parent's behavior.

Then use it for real: create `rust/base` holding the shared logic, and
collapse `rust/cli`, `rust/daemon`, `rust/no-std-lib`, `rust/public-lib`
into thin children that `extends = "rust/base@0.1.0"` and only override
what's actually different between them.

**Checkpoint:** all four Rust profiles generate the same output as before
(diff against Phase 6 / `foundry` output), but the four profile scripts are
now visibly smaller than their `foundry` static-file-tree equivalents —
this is the actual validation that scripting reduced duplication instead
of just adding a new way to do the same thing.

---

## Phase 8 — CLI wiring

**Done.** `new`, `profile list`, `verify`, `doctor`, and `diff-template` are wired through `cratelier-source::embedded`. `new` stages into memory and only touches disk if the target is empty, so `--dry-run` takes the identical path. `verify`/`diff-template` work off the `.cratelier/project.toml` each profile writes.

**Where:** `cratelier-cli`

Wire `cratelier-core` + `cratelier-source` (still just the `embedded`
module at this point) into the actual binary. Port the command surface
from `foundry/src/main.rs`: `new`, `profile list`, `verify`, `doctor`,
`diff-template`. Use the real filesystem `OutputSink` here for the first
time.

**Checkpoint:** `cratelier new my-cli --profile rust/cli --path ./my-cli`
produces a real directory on disk you can `cd` into and `cargo build`.

---

## Phase 9 — remote source resolution + trust gate

**Not started.** Blocked on nothing technical, but see Phase 11 — the CLI and the schema should be robust before anything untrusted is executed.

**Where:** `cratelier-source::git`, `cratelier-source::cache`, plus CLI
prompt/flag wiring

Only start this once Phase 8's local/embedded path is solid — the sandbox
model needs to be proven against your own trusted profiles first. Add
git-clone-by-pinned-ref fetching, a local cache directory, checksum
verification before a fetched profile is ever parsed or run. Wire the
`[script].network`/`.exec` capability flags from Phase 1 into actual engine
configuration (only register the host functions those flags unlock). Add
an explicit `--allow-network`/`--allow-exec` flag or interactive
confirmation in the CLI before running any script that isn't from a
built-in embedded profile.

**Checkpoint:** `cratelier new my-thing --profile git+https://example.com/some/template@v1` --
works, prompts for trust before running any script content, and a
tampered/re-tagged remote ref fails the checksum check instead of silently
running.

---

## Phase 10 — write the ADR for real

**Done.** `docs/adr/0001-scripted-profiles.md` is accepted, with the real host-function list, hook contract, staging semantics, and `extends`/`call_parent` behaviour.

**Where:** `docs/adr/0001-scripted-profiles.md` (already stubbed)

Fill in the "Decision" and "Consequences" sections now that the shape is
proven rather than speculative: the actual host function list, hook names,
capability flag semantics, and what `extends`/`call_parent` really ended up
looking like once Phase 7 forced the details to get concrete.

---

## Phase 11 — make the CLI robust

**Where:** `cratelier-cli`, `cratelier-core::project`

The command surface works; it is not yet hard to misuse. Before anyone
else's profiles run through it:

- a `text` variable type — descriptions and build targets are currently
  squeezed into `path`, which validates the wrong thing
- variable defaults in `profile.toml`, so a script stops re-implementing
  `default_to` and `--var` stops being the only way to see what is
  configurable
- interactive prompting for required variables when a terminal is attached,
  and `--yes`/non-interactive for CI
- `cratelier new` in an existing repo: generate only the missing files
  rather than refusing outright
- `doctor` reporting on the toolchain (rustc/cargo present, version against
  the recorded MSRV), not only on files

**Checkpoint:** every failure mode a first-time user can hit produces a
message naming what to do next, and `--help` alone is enough to generate any
embedded profile correctly.

---

## Phase 12 — make generation language-agnostic

**Where:** `cratelier-core::project`, `profiles/`

Nothing in the engine is Rust-specific, but the schema is: `Language` is a
closed enum with one variant, and `crate_ident`/`pascal_ident` are named for
Cargo. Generalise it:

- `language` becomes a validated free-form namespace, so `python/`,
  `typescript/`, and `go/` are additions to `profiles/`, not to `core`
- rename the identifier helpers to what they actually do (`snake_ident`,
  `pascal_ident`, `kebab_ident`) and stop implying a crate
- prove it with one non-Rust profile family — suggest `python/lib`, since
  its packaging metadata is different enough to catch Rust assumptions

**Checkpoint:** a `python/lib` profile generates a working project, and no
part of `cratelier-core` mentions Cargo.

---

## Phase 13 — distribution

**Where:** release tooling, not the crates

Getting the binary onto machines that don't have a Rust toolchain:

- tagged releases that build binaries for macOS (arm64, x86_64) and Linux
- a Homebrew tap with a formula pointing at those release artifacts
- `cargo install cratelier` staying viable for people who do have Rust

**Checkpoint:** `brew install <tap>/cratelier && cratelier new my-tool`
works on a machine with no Rust installed.

---

## Phase 14 — a registry of published profiles

**Where:** `cratelier-source`, plus whatever hosts the index

Phase 9 makes it possible to run a profile from a git URL. This makes it
possible to *find* one. Requires Phases 9 and 12 first — there is no point
in an index of profiles nobody can safely run, or that can only generate
Rust.

- an index mapping `language/name` to a source and its published versions
- `cratelier profile search`, and `profile list --remote`
- publishing: what a profile author runs, and what is checked before a
  profile is accepted (schema validity, that it generates, that its
  `required_files` are actually produced)
- trust presentation: the capability flags a profile requests, shown before
  it runs, every time it is not an embedded profile

**Checkpoint:** a profile authored outside this repository can be published,
found by search, and generated from — with its requested capabilities shown
and confirmed before any of its code runs.

---

## What NOT to do

- Don't build Phase 9 (remote fetch) before Phase 5's vertical slice is
  proven — there's no sandbox worth trusting until the mechanical model
  is solid.
- Don't let `cratelier-cli` grow logic — if you're writing something in
  `main.rs` that isn't argument parsing or a trust prompt, it belongs in
  `cratelier-core` or `cratelier-source` instead.
- Don't copy `foundry/src/lib.rs`'s `render_profile`/`interpolate`
  functions into the new engine — they're the thing being replaced, not a
  starting point for the new one. Only the *validation* logic (Phase 2)
  and the *file list* (Phase 6, as a target to match) are worth porting.
