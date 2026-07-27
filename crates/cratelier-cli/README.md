# cratelier

Generate and verify opinionated, scriptable repository baselines.

```sh
cargo install cratelier
cratelier new my-tool --profile rust/cli
```

A profile describes a whole starting project — manifests, licences,
governance files, CI, docs, and source — as a script rather than as a
directory to copy. The result compiles, lints clean, and passes the CI
workflow it ships with.

`cratelier update` then keeps that project from drifting: a profile
declares which files it keeps owning, and those track the profile as it
improves. Everything else is yours after the first write.

Full documentation: <https://github.com/SK1PPR/cratelier>

## License

Dual-licensed under Apache-2.0 or MIT, at your option.
