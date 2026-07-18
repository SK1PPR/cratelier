# 0001 — Scripted profiles via Rhai

Status: proposed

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
engine with no ambient filesystem/network/process access by default.
Scripts gain capabilities only through host functions explicitly
registered by cratelier-core. Profile inheritance (`extends` in
profile.toml) is resolved host-side, not via Rhai's own module system.

(Fill in the rest as the design solidifies: host function list, hook
names, capability flags, extends/call_parent semantics.)

## Consequences

TBD.
