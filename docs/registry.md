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
- Fetching over HTTP is not implemented yet. A remote base currently
  resolves from the cache alone.

## Publishing

The registry lives in this repository, under
[`registry/`](../registry/README.md), and is served as a static site.

1. A profile author runs `cratelier profile validate <path> --digest`.
2. They open a pull request adding
   `registry/profiles/<owner>/<language>/<name>.toml`: reference, summary,
   languages, and one `[[versions]]` block per published version, each
   naming a repository, a full commit SHA, a path, and that digest.
3. CI checks the submission is well formed, then clones the repository at
   that exact commit, validates the profile, recomputes the digest, and
   fails the pull request on any mismatch.
4. On merge, `cratelier-registry build` regenerates `v1/index.json` and it
   is deployed.

Nothing is accepted on the publisher's word. Everything in the index is
something CI reproduced.

### Why the registry holds no code

A published profile is *executed* on the machine that generates from it.
The registry could have served profile contents directly — it would be one
fewer moving part — but then compromising the registry would mean
compromising every machine that generated a project afterwards, silently.

Holding only metadata splits that: the registry says *where* a profile is
and *what it must hash to*, and the client checks the second before running
anything. A compromised index can point someone at a different repository —
which they can see, in the output, before it runs — but it cannot change
what a profile they have already pinned does. A compromised repository
cannot change history under a pinned commit without the digest failing.

### Immutability

A published version is never edited or removed. Someone has pinned it, and
changing what a pinned reference resolves to is precisely the failure this
design exists to prevent. New versions are appended.

### Generated, never edited

`v1/index.json` is built from the submissions and is not committed. It is
stamped with the commit's timestamp rather than the clock, so rebuilding
the same commit produces the same bytes — otherwise every regeneration
looks like a change and a real one becomes impossible to spot.
