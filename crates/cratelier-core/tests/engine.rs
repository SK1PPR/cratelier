use cratelier_core::engine::run_inline;

#[test]
fn calls_named_function_and_returns_its_value() {
    let script = "fn hello() { 42 }";
    let result = run_inline(script, "hello").expect("hello() should run");
    assert_eq!(result.as_int().unwrap(), 42);
}

#[test]
fn missing_function_name_fails_cleanly_not_panics() {
    let script = "fn hello() { 42 }";
    let result = run_inline(script, "does_not_exist");
    assert!(
        result.is_err(),
        "calling an undefined function should return Err"
    );
}

#[test]
fn malformed_script_fails_cleanly_not_panics() {
    let script = "fn hello( { this is not valid rhai";
    let result = run_inline(script, "hello");
    assert!(
        result.is_err(),
        "a script that fails to compile should return Err, not panic"
    );
}

#[test]
fn function_arguments_are_not_supported_yet() {
    // Documents current behavior: run_inline calls fn_name with zero
    // arguments. A script expecting parameters will fail at call time.
    let script = "fn add_one(x) { x + 1 }";
    let result = run_inline(script, "add_one");
    assert!(
        result.is_err(),
        "calling a function that expects an argument with none should fail"
    );
}
