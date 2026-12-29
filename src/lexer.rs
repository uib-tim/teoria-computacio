//! Lèxic del llenguatge de programes dels apunts.

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    /// Paraula: paraula clau, nom de vector/programa o símbol de diversos caràcters (`p0`, `S`).
    Ident(String),
    /// Símbol d'un sol caràcter: `0 1 2 # $ & * [ ] ...`
    Sym(String),
    LParen,
    RParen,
    Comma,
    Colon,
    Eq,
    Neq,
    LBrace,
    RBrace,
    Eof,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub tok: Tok,
    pub line: usize,
}

pub fn tokenize(src: &str) -> Vec<Token> {
    let mut out = Vec::new();
    for (idx, text) in src.lines().enumerate() {
        let line = idx + 1;
        let chars: Vec<char> = text.chars().collect();
        let mut i = 0;
        let mut first = true;
        while i < chars.len() {
            let c = chars[i];
            if c.is_whitespace() {
                i += 1;
                continue;
            }
            if c == '-' && chars.get(i + 1) == Some(&'-') {
                break;
            }
            // Número de línia copiat de les transparències ("12 dreta(ent)"): s'ignora.
            if first && c.is_ascii_digit() {
                let mut j = i;
                while j < chars.len() && chars[j].is_ascii_digit() {
                    j += 1;
                }
                if j < chars.len() && chars[j].is_whitespace() {
                    i = j;
                    first = false;
                    continue;
                }
            }
            first = false;
            let push = |out: &mut Vec<Token>, tok| out.push(Token { tok, line });
            match c {
                '(' => push(&mut out, Tok::LParen),
                ')' => push(&mut out, Tok::RParen),
                ',' => push(&mut out, Tok::Comma),
                ':' => push(&mut out, Tok::Colon),
                '=' => push(&mut out, Tok::Eq),
                '{' => push(&mut out, Tok::LBrace),
                '}' => push(&mut out, Tok::RBrace),
                '/' if chars.get(i + 1) == Some(&'=') => {
                    push(&mut out, Tok::Neq);
                    i += 1;
                }
                c if c.is_alphabetic() || c == '_' => {
                    let mut j = i;
                    while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '_') {
                        j += 1;
                    }
                    push(&mut out, Tok::Ident(chars[i..j].iter().collect()));
                    i = j;
                    continue;
                }
                c => push(&mut out, Tok::Sym(c.to_string())),
            }
            i += 1;
        }
    }
    let last = src.lines().count().max(1);
    out.push(Token { tok: Tok::Eof, line: last });
    out
}
