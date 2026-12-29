//! AST → llista de línies numerades com als apunts (posicions 1..=nF).

use crate::parser::{Cond, Program, Stmt, Term, Var};

#[derive(Debug, Clone, PartialEq)]
pub enum CTerm {
    Sym(String),
    Read(usize),
    ReadAccept,
}

#[derive(Debug, Clone)]
pub struct CCond {
    pub left: CTerm,
    pub negated: bool,
    pub right: CTerm,
}

/// Una línia numerada. Els salts són posicions (1-based) com als apunts.
#[derive(Debug, Clone)]
pub enum Line {
    Right(usize),
    Left(usize),
    Write(Option<usize>, CTerm), // None = accepta
    If { cond: CCond, on_false: usize },
    Else { to: usize },
    EndIf,
    While { cond: CCond, on_false: usize },
    EndWhile { to: usize },
    End,
}

#[derive(Debug, Clone)]
pub struct Compiled {
    pub name: String,
    pub vectors: Vec<String>, // primer els d'entrada
    pub n_inputs: usize,
    pub lines: Vec<Line>,
    pub src_lines: Vec<usize>, // línia del fitxer font de cada posició
    pub text: Vec<String>,     // programa expandit: text de cada posició, indentat
}

impl Compiled {
    pub fn n_f(&self) -> usize {
        self.lines.len()
    }
}

pub fn compile(p: &Program) -> Result<Compiled, String> {
    let vectors: Vec<String> = p.inputs.iter().chain(&p.locals).cloned().collect();
    for (i, v) in vectors.iter().enumerate() {
        if vectors[..i].contains(v) {
            return Err(format!("El vector '{v}' està declarat dues vegades"));
        }
    }
    let mut c = Compiled {
        name: p.name.clone(),
        n_inputs: p.inputs.len(),
        vectors,
        lines: vec![],
        src_lines: vec![],
        text: vec![],
    };
    block(&mut c, &p.body, 1)?;
    emit(&mut c, Line::End, p.end_line, 0, "fi".into());
    Ok(c)
}

fn emit(c: &mut Compiled, l: Line, src: usize, depth: usize, text: String) -> usize {
    c.lines.push(l);
    c.src_lines.push(src);
    c.text.push(format!("{}{text}", "  ".repeat(depth)));
    c.lines.len() // posició 1-based
}

/// Capçalera del programa expandit: `programa nom(...)` i declaracions.
pub fn header(c: &Compiled) -> Vec<String> {
    let mut h = vec![format!("programa {}({})", c.name, c.vectors[..c.n_inputs].join(", "))];
    if c.vectors.len() > c.n_inputs {
        h.push(format!("{}: vector", c.vectors[c.n_inputs..].join(", ")));
    }
    h
}

fn show_term(c: &Compiled, t: &CTerm) -> String {
    match t {
        CTerm::Sym(s) => s.clone(),
        CTerm::Read(v) => format!("llegir({})", c.vectors[*v]),
        CTerm::ReadAccept => "llegir(accepta)".into(),
    }
}

fn show_cond(c: &Compiled, k: &CCond) -> String {
    let op = if k.negated { "/=" } else { "=" };
    format!("{} {op} {}", show_term(c, &k.left), show_term(c, &k.right))
}

fn vec_idx(c: &Compiled, v: &str, line: usize) -> Result<usize, String> {
    c.vectors
        .iter()
        .position(|x| x == v)
        .ok_or_else(|| format!("Línia {line}: el vector '{v}' no està declarat"))
}

fn term(c: &Compiled, t: &Term, line: usize) -> Result<CTerm, String> {
    Ok(match t {
        Term::Sym(s) => CTerm::Sym(s.clone()),
        Term::Read(Var::Accept) => CTerm::ReadAccept,
        Term::Read(Var::Vec(v)) => CTerm::Read(vec_idx(c, v, line)?),
    })
}

fn cond(c: &Compiled, k: &Cond, line: usize) -> Result<CCond, String> {
    Ok(CCond { left: term(c, &k.left, line)?, negated: k.negated, right: term(c, &k.right, line)? })
}

fn block(c: &mut Compiled, b: &[Stmt], d: usize) -> Result<(), String> {
    for s in b {
        match s {
            Stmt::Right { vec, line } => {
                let i = vec_idx(c, vec, *line)?;
                emit(c, Line::Right(i), *line, d, format!("dreta({vec})"));
            }
            Stmt::Left { vec, line } => {
                let i = vec_idx(c, vec, *line)?;
                emit(c, Line::Left(i), *line, d, format!("esquerra({vec})"));
            }
            Stmt::Write { target, term: t, line } => {
                let tgt = match target {
                    Var::Accept => None,
                    Var::Vec(v) => Some(vec_idx(c, v, *line)?),
                };
                let t = term(c, t, *line)?;
                let txt = format!("escriure({}, {})", tgt.map_or("accepta", |v| &c.vectors[v]), show_term(c, &t));
                emit(c, Line::Write(tgt, t), *line, d, txt);
            }
            Stmt::If { cond: k, then, els, line, end_line } => {
                let k = cond(c, k, *line)?;
                let txt = format!("si {} llavors", show_cond(c, &k));
                let at = emit(c, Line::If { cond: k, on_false: 0 }, *line, d, txt);
                block(c, then, d + 1)?;
                let on_false = if let Some((else_line, eb)) = els {
                    let e = emit(c, Line::Else { to: 0 }, *else_line, d, "si_no".into());
                    block(c, eb, d + 1)?;
                    let end = emit(c, Line::EndIf, *end_line, d, "fsi".into());
                    c.lines[e - 1] = Line::Else { to: end };
                    e + 1
                } else {
                    emit(c, Line::EndIf, *end_line, d, "fsi".into())
                };
                if let Line::If { on_false: f, .. } = &mut c.lines[at - 1] {
                    *f = on_false;
                }
            }
            Stmt::While { cond: k, body, line, end_line } => {
                let k = cond(c, k, *line)?;
                let txt = format!("mentre {} fer", show_cond(c, &k));
                let at = emit(c, Line::While { cond: k, on_false: 0 }, *line, d, txt);
                block(c, body, d + 1)?;
                let end = emit(c, Line::EndWhile { to: at }, *end_line, d, "fmentre".into());
                if let Line::While { on_false: f, .. } = &mut c.lines[at - 1] {
                    *f = end + 1;
                }
            }
            Stmt::Call { line, .. } => return Err(format!("Línia {line}: crida sense expandir")),
        }
    }
    Ok(())
}
