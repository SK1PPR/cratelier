# Command reference

Every command runs once and exits. The only thing cratelier ever asks for
is a variable value during `new`, and only with a terminal attached.

Run `cratelier <command> --help` for the authoritative flags; this page is
about what each one is *for*.

---

## `cratelier new [NAME]`

Generate a project.

```sh
cratelier new my-tool --profile rust/cli
cratelier new my-tool --profile python/lib --var python_version=3.12
```

| Flag | |
|---|---|
| `--profile <ref>` | Which profile. Default `rust/cli` |
| `--path <dir>` | Where. Defaults to a directory named after the project |
| `--var name=value` | A profile variable. Repeatable |
| `--dry-run` | Report what would be written, write nothing |
| `--yes`, `-y` | Never prompt; fail listing what was missing |
| `--into-existing` | Write only files the directory does not already have |

Generation is staged in memory and only touches disk if the whole profile
ran, so a failure never leaves half a project behind. `--dry-run` takes the
identical path.

The name is optional so it can be prompted for. Leave it out with a
terminal attached and cratelier asks for it, along with any other variable
you did not supply, validating each answer as you give it. Piped or in CI
it fails instead, listing everything that was missing at once.

`--into-existing` is for adopting a profile in a repository that already
has files. Nothing is ever overwritten; run `cratelier update` afterwards
to take the template-owned files.

---

## `cratelier update`

Take template-owned files back from the profile that generated this
project.

```sh
cratelier update --dry-run
cratelier update
```

Regenerates from the profile and variable values recorded in
`.cratelier/project.toml`, then acts on each file according to who owns it:

| | project has it | project lacks it |
|---|---|---|
| **managed** | overwritten | added |
| **seeded** | `kept (yours)` | `absent (yours)` |

A profile declares which files it manages — see
[writing-profiles.md](writing-profiles.md). Everything else it generated is
yours after the first write.

**It never deletes**, and it never restores a seeded file you removed:
deleting one is a decision an update must not silently undo.

Regenerating from the *recorded* values rather than today's defaults means
an update applies the profile's changes without retroactively changing
answers you gave.

---

## `cratelier verify`

Check a generated project still has everything its profile requires.

Exits non-zero and lists what is missing. This is the check worth putting
in your own CI — it catches a file deleted in a refactor that nobody
noticed.

---

## `cratelier diff-template`

Show how a project has diverged from the template it came from.

Regenerates and compares, reporting `modified:` and `missing:` per file.
Exits non-zero when anything differs; `--allow-drift` reports without
failing.

Unlike `update`, this ignores ownership and reports every difference — the
question it answers is "what changed", which is useful whoever owns the
file.

---

## `cratelier doctor`

One report on a generated project: which profile produced it, the variable
values it used, the `extends` chain that resolved, and how many required
files are present.

Never fails. A directory that is not a cratelier project is a finding, not
a crash.

---

## `cratelier profile list`

The profiles built into this binary, with what each generates.

---

## `cratelier profile validate`

Check that a profile generates what it promises.

```sh
cratelier profile validate ./my-profile/0.1.0 --digest
cratelier profile validate --all
```

Runs the profile against synthesised variable values and reports anything
it declared in `required_files` but never wrote. This is what a profile
author runs before publishing, and what the registry runs on submission.

`--digest` prints the `sha256:` content digest — the identity the registry
records and a client verifies before running anything.

`--all` checks every built-in profile. Worth running in CI if you maintain
profiles.

---

## `cratelier search [QUERY]`

Find published profiles.

```sh
cratelier search rust
cratelier search web --verbose
```

Matches name, language, reference, tags, and summary, in that order of
preference. `--verbose` also shows the source repository, pinned revision,
and any capabilities a profile requests.

Every result says where the answer came from, because a cached index can be
stale and you should not have to guess whether it is.

`CRATELIER_REGISTRY` overrides the registry: an HTTPS URL, a `file://`
URL, or a plain path. HTTP fetching is not implemented yet — a remote
registry currently resolves from cache alone, and says so.
