# cratelier-source

Profile resolution for [cratelier](https://github.com/SK1PPR/cratelier):
finding a profile and safely obtaining its contents before
`cratelier-core` ever parses or runs them.

You probably want the [`cratelier`](https://crates.io/crates/cratelier)
binary instead.

## What is here

| Module | |
|---|---|
| `embedded` | The profiles compiled into the binary, and `extends` chain resolution |
| `registry` | The metadata index that publishes profiles from elsewhere |
| `reference` | Parsing `language/name@version` and `@owner/language/name@version` |

The `profiles/` directory in this crate is the built-in profile set —
`rust/base`, `rust/cli`, `rust/daemon`, `rust/public-lib`,
`rust/no-std-lib`, `python/base`, `python/lib`, `python/cli` — embedded at
build time so generation needs no network and no cache.

## Trust boundary

Everything risky lives here rather than in `cratelier-core`: network
access, arbitrary paths, and deciding whether something fetched from
elsewhere can be believed. Keeping it in one crate makes it obvious in
review when a change touches that boundary.

The registry stores metadata only — a repository, a pinned commit, a path,
and an expected digest. It never serves profile contents. See
[`docs/registry.md`](https://github.com/SK1PPR/cratelier/blob/master/docs/registry.md).

## License

Dual-licensed under Apache-2.0 or MIT, at your option.
