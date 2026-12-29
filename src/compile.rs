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
    };
    block(&mut c, &p.body)?;
    emit(&mut c, Line::End, p.end_line);
    Ok(c)
}

fn emit(c: &mut Compiled, l: Line, src: usize) -> usize {
    c.lines.push(l);
    c.src_lines.push(src);
    c.lines.len() // posició 1-based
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

fn block(c: &mut Compiled, b: &[Stmt]) -> Result<(), String> {
    for s in b {
        match s {
            Stmt::Right { vec, line } => {
                let i = vec_idx(c, vec, *line)?;
                emit(c, Line::Right(i), *line);
            }
            Stmt::Left { vec, line } => {
                let i = vec_idx(c, vec, *line)?;
                emit(c, Line::Left(i), *line);
            }
            Stmt::Write { target, term: t, line } => {
                let tgt = match target {
                    Var::Accept => None,
                    Var::Vec(v) => Some(vec_idx(c, v, *line)?),
                };
                let t = term(c, t, *line)?;
                emit(c, Line::Write(tgt, t), *line);
            }
            Stmt::If { cond: k, then, els, line, end_line } => {
                let k = cond(c, k, *line)?;
                let at = emit(c, Line::If { cond: k, on_false: 0 }, *line);
                block(c, then)?;
                let on_false = if let Some((else_line, eb)) = els {
                    let e = emit(c, Line::Else { to: 0 }, *else_line);
                    block(c, eb)?;
                    let end = emit(c, Line::EndIf, *end_line);
                    c.lines[e - 1] = Line::Else { to: end };
                    e + 1
                } else {
                    emit(c, Line::EndIf, *end_line)
                };
                if let Line::If { on_false: f, .. } = &mut c.lines[at - 1] {
                    *f = on_false;
                }
            }
            Stmt::While { cond: k, body, line, end_line } => {
                let k = cond(c, k, *line)?;
                let at = emit(c, Line::While { cond: k, on_false: 0 }, *line);
                block(c, body)?;
                let end = emit(c, Line::EndWhile { to: at }, *end_line);
                if let Line::While { on_false: f, .. } = &mut c.lines[at - 1] {
                    *f = end + 1;
                }
            }
        }
    }
    Ok(())
}
