pub mod automata;
pub mod batch;
pub mod compile;
pub mod expand;
pub mod lexer;
pub mod machine;
pub mod nondet;
pub mod numbers;
pub mod parser;
pub mod regex;
pub mod wasm;

/// Parseja, expandeix les crides i compila el programa principal (el darrer del fitxer).
pub fn load(src: &str) -> Result<compile::Compiled, String> {
    load_main(src, "").map(|(c, _)| c)
}

/// Com `load`, triant el principal pel nom ("" = el darrer). Retorna també els noms de tots.
pub fn load_main(src: &str, main: &str) -> Result<(compile::Compiled, Vec<String>), String> {
    let progs = parser::parse(src)?;
    let names: Vec<String> = progs.iter().map(|p| p.name.clone()).collect();
    let idx = if main.is_empty() {
        progs.len() - 1
    } else {
        names.iter().position(|n| n == main).ok_or_else(|| format!("No hi ha cap programa anomenat '{main}'"))?
    };
    let c = compile::compile(&expand::expand(&progs, idx)?)?;
    Ok((c, names))
}
