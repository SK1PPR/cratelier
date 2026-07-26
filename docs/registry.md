# The cratelier registry

`cratelier.khushal.net` is a metadata index. It answers "what profiles
exist, where do they live, and what should they hash to" — and nothing
else. It never serves a profile's contents.

That split is the whole security design. Profiles live in Git repositories,
normally GitHub, pinned to a commit. The registry records the digest of the
profile at that commit. A client fetches from Git, digests what it got, and
compares. A compromised registry can misdirect you to a different
repository, but it cannot silently change what a profile you have already
recorded does — and a compromised repository cannot change history under a
pinned commit without the digest failing.

## References

| Form | Meaning |
|---|---|
| `rust/cli` | A profile built into the binary |
| `rust/cli@0.1.0` | The same, pinned |
| `@khushal/rust/cli` | A profile published by `khushal` |
| `@khushal/rust/cli@0.2.0` | The same, pinned |

The leading `@owner` is what keeps the two namespaces apart. A published
profile can never shadow a built-in one, no matter what it calls itself,
because a reference without an `@` never resolves to the registry.

Unpinned references take the newest published version. Pin in anything that
has to be reproducible.

## Wire format

Static JSON, versioned by path. A client that understands `/v1/` keeps
working when `/v2/` appears beside it.

### `GET /v1/index.json`

The whole catalogue, in one document. It is small enough to be one request
and cacheable enough to be worth it.

```json
{
  "generated_at": "2026-07-27T00:00:00Z",
  "profiles": [
    {
      "reference": "@khushal/rust/axum-service",
      "latest": "0.2.0",
      "summary": "An HTTP service built on axum.",
      "languages": ["rust"],
      "tags": ["web", "server"],
      "versions": [
        {
          "version": "0.2.0",
          "git": "https://github.com/khushal/cratelier-profiles",
          "rev": "1111111111111111111111111111111111111111",
          "path": "profiles/rust/axum-service/0.2.0",
          "digest": "sha256:...",
          "capabilities": { "network": false, "exec": false }
        }
      ]
    }
  ]
}
```

Field notes, where the reason is not obvious:

- **`rev` is a full 40-character commit SHA.** Never a branch, never a tag.
  Both can be moved after a digest was recorded, which would turn the
  digest check into a formality.
- **`languages` is a list.** A profile that generates a Rust backend with a
  TypeScript frontend has no single language, and pretending otherwise
  would make it unfindable by half its users.
- **`capabilities` mirrors the profile's `[script]` table**, so a client can
  show what a profile wants *before* fetching it. It is a claim by the
  publisher, not a guarantee: the engine enforces the real thing by only
  registering the host functions a capability unlocks.
- **`generated_at` is informational.** Clients cache on their own schedule.
  Trusting a server-supplied timestamp to decide freshness invites a stale
  index that claims to be fresh.

### `GET /v1/profiles/<language>/<name>.json`

Reserved for per-profile detail — full version history, README, changelog —
once the index gets large enough that shipping everything in one document
stops being reasonable. Not implemented; the index carries `versions`
inline for now.

## Client behaviour

- `CRATELIER_REGISTRY` overrides the base. It accepts an HTTPS URL, a
  `file://` URL, or a plain path, so a private registry and a test fixture
  need no special handling.
- The index is cached under `$XDG_CACHE_HOME/cratelier/index.json`.
- Every command that reads the index reports where its answer came from. A
  cached answer can be stale, and the user should not have to guess whether
  it is.
- Fetching over HTTP is not implemented yet — see `docs/PLAN.md`, Step 6. A
  remote base currently resolves from the cache alone.

## Publishing

Not implemented — `docs/PLAN.md`, Step 7. The intended shape:

1. A profile author runs `cratelier profile validate <path>` until it
   passes, then `--digest` to get the content digest.
2. They open a pull request against the registry repository adding a small
   TOML file: reference, git URL, revision, path, digest.
3. CI on that repository fetches the profile at that revision, validates it
   the same way, recomputes the digest, and refuses the submission if
   either fails.
4. A generator turns accepted submissions into the JSON above.

Nothing is accepted on the publisher's word. Everything in the index is
something CI reproduced.
