// Throwaway profile for the Phase 5 vertical slice: the smallest script
// that proves profile.toml parsing, hook dispatch, the `write_file` host
// function, and the OutputSink all line up. Not a real Rust profile.
//
// Backtick strings interpolate `${...}` but do not process escape
// sequences, so newlines in a template are written out literally.

fn generate(vars) {
    write_file("README.md", `# ${vars.project_name}

Hello from a profile script.
`);
}
