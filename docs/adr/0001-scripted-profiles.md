# 0001 — Scripted profiles via Rhai

Status: accepted

## Context

The previous implementation (now kept as reference at `foundry/`) generated
projects by copying a static file tree and substituting exactly two fixed
variables (`{{project_name}}`, `{{crate_ident}}`). It explicitly did not
execute any embedded code. That model cannot express conditional file
inclusion, computed variables, or shared logic across profiles, and it
doesn't extend to a community template library where profiles need real
logic without becoming an arbitrary-code-execution risk.

## Decision

Adopt Rhai as the profile scripting language, embedded via a Rust-native
engine with no ambient filesystem, network, or process access. Scripts gain
capabilities only through host functions explicitly registered by
`cratelier-core`. Profile inheritance is resolved host-side, not via Rhai's
own module system.

The details below are what the implementation settled on, not what was
speculated before it existed.

### Hooks

A profile script is a set of functions. The engine calls one by name, with
the variable map as its single argument:

```rhai
fn generate(vars) { ... }
```

`generate` is the only hook cratelier calls today. `run_hook` takes the name
as a parameter, so adding `verify` or `migrate` later needs no engine
change. A hook's return value is ignored — its writes are its output.

### Host functions

The complete set a script can call. Anything not on this list does not
exist inside a profile:

| Function | Effect |
|---|---|
| `write_file(path, contents)` | Queue a generated file |
| `asset(name)` | Read a verbatim file the profile ships, as a string |
| `copy_asset(name, dest)` | Queue a verbatim file unchanged |
| `crate_ident(name)` | `"my-crate"` → `"my_crate"` |
| `pascal_ident(name)` | `"my-crate"` → `"MyCrate"` |
| `call_parent(vars)` | Run the nearest ancestor's version of this hook |

Notably absent: reading arbitrary paths, running commands, opening sockets,
reading environment variables, and `eval` (explicitly disabled). A script
that reaches for any of them fails rather than escaping the sandbox.

### Writes are staged, not streamed

`write_file` appends to an in-memory log. Nothing reaches the `OutputSink`
until the hook returns successfully. A script that throws halfway through
leaves nothing behind, which is what makes `--dry-run` and "generate only
into an empty directory" honest rather than best-effort. Later writes to the
same path win, which is also how a child overrides a file its parent wrote.

### Resource ceilings

Every engine gets a bounded operation count, call depth, and string size.
The expression-depth limits are raised well above Rhai's defaults, because
templates are long concatenation chains and the defaults reject them.

### `extends` and `call_parent`

`extends = "rust/base@0.1.0"` in `profile.toml` is data, not behaviour:
`cratelier-core` never fetches anything. `cratelier-source` walks the
`extends` links, produces a chain ordered root-first, and hands the whole
chain to the engine.

Dispatch is late-bound by name. A hook call runs at the deepest level of the
chain that defines it; levels that do not define it are skipped entirely. A
definition can delegate upward with `call_parent(vars)`, which finds the
next ancestor defining the *same* hook.

The vars a child passes to `call_parent` need not be the vars it received.
That is the configuration mechanism: a child sets `crate_kind`, `summary`,
`package_extra` and so on, then delegates, and the parent writes the shared
files accordingly. It replaced a design where a parent would have had to
know about its children.

Assets merge across the chain with the child shadowing the parent under the
same name — the same rule as hooks.

Cycles and runaway chains are rejected by the resolver, not the engine.

### Capability flags

`[script].network` and `[script].exec` are parsed and carried on the profile
today but unlock nothing, because no host function needs them yet. They are
the hook the trust gate will use once remote profiles exist: the flags
declare what a profile wants, the CLI decides whether to grant it, and the
engine registers host functions accordingly. Profiles embedded in the binary
are exempt — the user already chose to run it.

## Consequences

**What this makes easy.** Four Rust profiles share one parent and are a few
dozen lines each; the shared workspace, licences, governance files, CI, and
provenance record are written once. Conditional output (a `[lib]` rather
than a `[[bin]]` target, an older resolver for an older edition) is an `if`
rather than a second copy of a file tree. A new profile is two files.

**What this makes hard.** Templates are string literals inside a scripting
language, so they inherit its escaping rules — a literal backtick is
doubled, and a GitHub Actions `${{ ... }}` has to be assembled rather than
written. Tests assert on those artifacts specifically, because getting one
wrong produces plausible-looking but corrupt output rather than an error.

**What is now load-bearing.** The host function list is the security
boundary. Every addition widens what an untrusted profile can do, so each
one deserves the scrutiny of a new syscall — especially once profiles can
come from somewhere other than this repository.

**If this is reversed.** Static file trees cannot express the base/child
split, so unwinding this means re-duplicating shared files across every
profile and dropping conditional generation. The `profile.toml` schema,
`OutputSink`, and the verification model would survive unchanged; only the
`engine` module and the `.rhai` files are specific to this decision.
