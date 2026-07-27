# Writing a profile

A profile is a directory with two files:

```
my-profile/0.1.0/
  profile.toml     what it accepts, and what it promises to produce
  profile.rhai     what it produces
  files/           optional verbatim content the script can copy
```

Check it as you go — this is the same check the registry runs on
submission:

```sh
cratelier profile validate ./my-profile/0.1.0
```

It runs your `generate` hook against synthesised values and tells you if
you promised a file you never wrote.

---

## `profile.toml`

```toml
format_version = 1
language = "rust"
name = "cli"
template_version = "0.1.0"
extends = "rust/base@0.1.0"      # optional

[variables.project_name]
type = "kebab-case"
required = true
description = "The name of the project."

[variables.edition]
type = "choice"
one_of = ["2018", "2021", "2024"]
default = "2024"
description = "The Rust edition the workspace uses."

[verification]
required_files = ["Cargo.toml", "README.md"]

[files]
managed = [".github/", "LICENSE-MIT", ".gitignore"]

[script]
entrypoint = "profile.rhai"
network = false
exec = false
```

### Variable types

| `type` | Accepts | Extra keys |
|---|---|---|
| `kebab-case` | `my-thing` | |
| `snake-case` | `my_thing` | |
| `screaming-snake-case` | `MY_THING` | |
| `pascal-case` | `MyThing` | |
| `semver` | `1.85.0` | |
| `path` | a relative path, no `..` | |
| `text` | anything without control characters | `max_length` |
| `choice` | one of a fixed set | `one_of` (required) |

`required = true` means the user must supply it — unless you also give a
`default`, which satisfies it. A `default` is validated against its own
type when the profile is parsed, so a malformed one is your problem at
`profile validate` rather than your users' at generation.

`description` is shown when cratelier prompts for a value, so write it for
someone who has never seen your profile.

### `[verification]`

`required_files` is the promise your profile makes: these must exist in a
generated project, and `cratelier verify` checks them. `profile validate`
fails if your script does not actually write one.

### `[files]`

Which generated files the template keeps owning. This is what
`cratelier update` acts on:

- **Managed** — listed here. A CI workflow, a licence, a `.gitignore`.
  `update` overwrites these, which is how a fix to your profile reaches
  projects generated from it months ago.
- **Seeded** — everything else. A `README.md`, a `src/main.rs`. Written
  once to give the project a start; the project's from then on, and
  `update` never touches them.

An entry ending in `/` claims everything beneath it, so `.github/` covers a
workflow you add later without every project re-declaring it. A profile
that declares nothing owns nothing, and `update` becomes a no-op.

Be conservative. Managing a file people expect to edit means silently
reverting their work.

### `[script]`

`network` and `exec` declare what your script wants to be allowed to do.
Neither unlocks anything yet — no host function needs them — but they are
what a user sees before running a published profile, so declare honestly.

---

## `profile.rhai`

The script is [Rhai](https://rhai.rs). It defines hooks; cratelier calls
them.

```rhai
fn generate(vars) {
    write_file("README.md", `# ${vars.project_name}`);
    write_dual_license(`The ${vars.project_name} authors`);
    write_gitignore("rust");
}
```

`generate` is the only hook called today. Its return value is ignored —
what it writes is the output.

### Host functions

This is the complete list. A profile cannot read a file, open a socket,
run a command, or read an environment variable, and `eval` is disabled.

**Writing**

| | |
|---|---|
| `write_file(path, contents)` | Write a generated file |
| `copy_asset(name, dest)` | Copy a file from `files/` unchanged |
| `asset(name)` | Read a file from `files/` as a string |

**Standard library**

| | |
|---|---|
| `write_mit_license(holder)` | `LICENSE-MIT`, with the copyright line filled in |
| `write_apache_license()` | `LICENSE-APACHE`, full text |
| `write_dual_license(holder)` | Both |
| `write_gitignore(ecosystem)` | `rust`, `python`, `node`, `go`, or `generic` |
| `write_editorconfig()` | `.editorconfig` |
| `render(template, values)` | `{{name}}` substitution |
| `indent(text, spaces)` | Indent a block, for splicing into YAML or TOML |

**Names**

| | |
|---|---|
| `snake_ident(name)` | `my-thing` → `my_thing` |
| `kebab_ident(name)` | `my_thing` → `my-thing` |
| `pascal_ident(name)` | `my-thing` → `MyThing` |

**Inheritance**

| | |
|---|---|
| `call_parent(vars)` | Run the nearest ancestor's version of this hook |

**Prelude** — plain Rhai functions, always in scope, overridable:

| | |
|---|---|
| `fence()` | ` ``` ` |
| `gha(expr)` | A GitHub Actions `${{ ... }}` expression |
| `default_to(value, fallback)` | The value, or a fallback if unset |
| `is_set(value)` | Whether a value was supplied |

### Paths

Every path is relative to the project being generated. Absolute paths and
`..` segments are refused: a profile can only write inside the project it
is generating. Because writes are staged until the hook returns, a script
that tries writes nothing at all — not even the files it wrote first.

---

## Rhai's string rules

This is where profiles actually go wrong, so it is worth reading before
you write a template.

Backtick strings interpolate `${...}` and **do not process escape
sequences**. So a newline in a template is a literal newline, and `\n`
stays as the two characters `\` and `n` — which is exactly right when you
are generating Rust or Python source that wants a `\n` escape in *its*
output.

```rhai
write_file("main.rs", `fn main() {
    println!("hello");
}
`);
```

**A literal backtick is written twice.** Markdown inline code becomes
` ``code`` `, which produces `` `code` ``. For a fence, use `fence()`
rather than six backticks.

**`${` opens an interpolation**, so a GitHub Actions expression cannot be
written literally. Use `gha("matrix.os")`.

When a template is dense with backticks or `${`, stop fighting it: put the
file in `files/` and use `render`.

```rhai
write_file("ci.yml", render(asset("ci.yml.template"), vars));
```

`render` leaves an unknown `{{placeholder}}` visible rather than replacing
it with nothing — a typo you can see beats a silent blank.

Two more things that will bite you once each: `module` is a reserved word
in Rhai, and a Rhai function cannot see variables outside itself, so pass
what a helper needs as arguments.

---

## Inheriting from another profile

`extends = "rust/base@0.1.0"` makes your profile a child. Hooks dispatch to
the most-derived profile that defines them, and `call_parent(vars)` runs
the nearest ancestor's version.

The vars you pass up need not be the ones you received. That is how a child
configures its parent:

```rhai
fn generate(vars) {
    vars.profile_ref = "rust/cli@0.1.0";
    vars.summary = "A command-line tool.";
    vars.crate_kind = "bin";
    call_parent(vars);          // base writes everything shared

    write_main(vars.project_name);   // and this is what makes it a CLI
}
```

Assets merge across the chain, with the child shadowing the parent under
the same name. A child writing to a path its parent already wrote wins,
because later writes replace earlier ones — that is how you override one
file without reimplementing the rest.

Look at `crates/cratelier-source/profiles/rust/` for a worked example:
`base` holds everything shared, and four children are a few dozen lines
each.

---

## Provenance

Write `.cratelier/project.toml` from your `generate` hook. Without it,
`verify`, `update`, and `diff-template` do not know what produced the
project:

```rhai
write_file(".cratelier/project.toml", `profile = "${profile_ref}"

[variables]
project_name = "${name}"
`);
```

Record every variable you were given. `update` regenerates from these
exact values rather than from today's defaults, so an update applies your
profile's changes without retroactively changing the user's answers.

---

## Publishing

See [registry.md](registry.md). In short: validate it, get its digest,
open a pull request against the registry with your repository, a pinned
commit, and that digest. CI reproduces the digest before anything is
accepted.
