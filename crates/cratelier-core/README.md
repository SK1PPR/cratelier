# cratelier-core

The profile model and generation engine behind
[cratelier](https://github.com/SK1PPR/cratelier). No CLI, and no direct
I/O — everything it writes goes through an `OutputSink`, so generation can
be tested against an in-memory filesystem.

You probably want the [`cratelier`](https://crates.io/crates/cratelier)
binary instead. Use this crate to embed profile generation in something
else.

## What is here

| Module | |
|---|---|
| `project` | The `profile.toml` schema, parsing, and variable validation |
| `engine` | The Rhai engine, the host functions profiles may call, hook dispatch, and `extends`/`call_parent` |
| `stdlib` | Licences, `.gitignore`s, and the other files every project needs |
| `fs` | `OutputSink`, its in-memory and real-filesystem implementations, and the containment rule |
| `verify` | Required-file checks, template drift, and variable validation |
| `update` | Deciding what a project should take back from its template |
| `package` | Validating a profile, and the digest that identifies it |
| `vars` | Derived variables — `snake_ident` and friends |

## Sandbox

Profile scripts get no ambient filesystem, network, or process access. They
can compute values and call the host functions this crate registers, and
nothing else. Writes are staged and only handed to the sink once a hook
returns, so a script that fails partway through leaves nothing behind, and
a path that would escape the project is refused outright.

See [`docs/adr/0001-scripted-profiles.md`](https://github.com/SK1PPR/cratelier/blob/master/docs/adr/0001-scripted-profiles.md)
for the reasoning, and the host function list.

## License

Dual-licensed under Apache-2.0 or MIT, at your option.
