pub mod compile;
pub mod lexer;
pub mod machine;
pub mod parser;
pub mod wasm;

/// Parseja i compila el programa principal (el darrer del fitxer).
pub fn load(src: &str) -> Result<compile::Compiled, String> {
    let progs = parser::parse(src)?;
    compile::compile(progs.last().unwrap())
}
