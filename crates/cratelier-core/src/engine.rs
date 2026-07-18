use rhai::Scope;

pub fn run_inline(script: &str, fn_name: &str) -> Result<rhai::Dynamic, Box<rhai::EvalAltResult>> {
    let engine = rhai::Engine::new();
    let ast = engine
        .compile(script)
        .map_err(|e| Box::new(rhai::EvalAltResult::ErrorParsing(*e.0, e.1)))?;
    engine.call_fn(&mut Scope::new(), &ast, fn_name, ())
}
