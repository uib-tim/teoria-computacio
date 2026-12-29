//! Crides a subprogrames (tema 2): `rutina1(v1,...,vh)` no és una crida en execució, és
//! substituir-la pel bloc principal de `rutina1`, canviant els seus vectors d'entrada per
//! `v1..vh` (per referència) i reanomenant-ne els interns si xoquen. `accepta` és compartida.

use crate::parser::{Arg, Cond, Program, Stmt, Term, Var};
use std::collections::HashMap;

/// Retorna el programa `main` amb totes les crides expandides; els vectors interns de les
/// rutines passen a ser vectors interns seus.
pub fn expand(progs: &[Program], main: usize) -> Result<Program, String> {
    for (i, p) in progs.iter().enumerate() {
        if progs[..i].iter().any(|q| q.name == p.name) {
            return Err(format!("Hi ha dos programes amb el nom '{}'", p.name));
        }
    }
    let m = &progs[main];
    let mut x = Expander { progs, names: m.inputs.iter().chain(&m.locals).cloned().collect(), stack: vec![] };
    let map: HashMap<String, String> = x.names.iter().map(|n| (n.clone(), n.clone())).collect();
    let body = x.inline(m, &map)?;
    let locals = x.names[m.inputs.len()..].to_vec();
    Ok(Program { name: m.name.clone(), inputs: m.inputs.clone(), locals, body, end_line: m.end_line })
}

struct Expander<'a> {
    progs: &'a [Program],
    /// Tots els vectors del programa expandit (primer els d'entrada del principal).
    names: Vec<String>,
    stack: Vec<String>,
}

impl Expander<'_> {
    fn fresh(&mut self, base: &str) -> String {
        let mut name = base.to_string();
        let mut k = 2;
        while self.names.contains(&name) {
            name = format!("{base}_{k}");
            k += 1;
        }
        self.names.push(name.clone());
        name
    }

    /// Cos de `p` amb els noms traduïts per `map` (noms de `p` → noms finals).
    fn inline(&mut self, p: &Program, map: &HashMap<String, String>) -> Result<Vec<Stmt>, String> {
        self.stack.push(p.name.clone());
        let out = self.block(&p.body, map);
        self.stack.pop();
        out
    }

    fn block(&mut self, b: &[Stmt], map: &HashMap<String, String>) -> Result<Vec<Stmt>, String> {
        let mut out = Vec::new();
        for s in b {
            match s {
                Stmt::Call { name, args, line } => out.extend(self.call(name, args, *line, map)?),
                s => out.push(self.stmt(s, map)?),
            }
        }
        Ok(out)
    }

    fn call(&mut self, name: &str, args: &[Arg], line: usize, map: &HashMap<String, String>) -> Result<Vec<Stmt>, String> {
        let Some(callee) = self.progs.iter().find(|p| p.name == name) else {
            return Err(format!("Línia {line}: no hi ha cap programa anomenat '{name}'"));
        };
        if self.stack.iter().any(|n| n == name) {
            return Err(format!("Línia {line}: crida recursiva a '{name}' (les crides s'expandeixen, no poden ser recursives)"));
        }
        if args.len() != callee.inputs.len() {
            return Err(format!(
                "Línia {line}: '{name}' té {} vectors d'entrada, però se n'hi passen {}",
                callee.inputs.len(),
                args.len()
            ));
        }
        let mut out = Vec::new();
        let mut inner = HashMap::new();
        for (param, arg) in callee.inputs.iter().zip(args) {
            let target = match arg {
                Arg::Vec(v) => vec_name(map, v, line)?,
                // Un terme es copia a un vector intern nou abans del cos de la rutina.
                Arg::Term(t) => {
                    let tmp = self.fresh("_arg");
                    out.push(Stmt::Write { target: Var::Vec(tmp.clone()), term: term(map, t, line)?, line });
                    tmp
                }
            };
            if inner.values().any(|v| *v == target) {
                return Err(format!("Línia {line}: el vector '{target}' es passa dues vegades a '{name}'"));
            }
            inner.insert(param.clone(), target);
        }
        // ponytail: interns nous a cada crida (comencen buits); dins un bucle es reutilitzen.
        for l in &callee.locals {
            let fresh = self.fresh(l);
            inner.insert(l.clone(), fresh);
        }
        out.extend(self.inline(callee, &inner)?);
        Ok(out)
    }

    fn stmt(&mut self, s: &Stmt, map: &HashMap<String, String>) -> Result<Stmt, String> {
        Ok(match s {
            Stmt::Right { vec, line } => Stmt::Right { vec: vec_name(map, vec, *line)?, line: *line },
            Stmt::Left { vec, line } => Stmt::Left { vec: vec_name(map, vec, *line)?, line: *line },
            Stmt::Write { target, term: t, line } => Stmt::Write {
                target: var(map, target, *line)?,
                term: term(map, t, *line)?,
                line: *line,
            },
            Stmt::If { cond: c, then, els, line, end_line } => Stmt::If {
                cond: cond(map, c, *line)?,
                then: self.block(then, map)?,
                els: match els {
                    Some((l, b)) => Some((*l, self.block(b, map)?)),
                    None => None,
                },
                line: *line,
                end_line: *end_line,
            },
            Stmt::While { cond: c, body, line, end_line } => Stmt::While {
                cond: cond(map, c, *line)?,
                body: self.block(body, map)?,
                line: *line,
                end_line: *end_line,
            },
            Stmt::Call { .. } => unreachable!(),
        })
    }
}

fn vec_name(map: &HashMap<String, String>, v: &str, line: usize) -> Result<String, String> {
    map.get(v).cloned().ok_or_else(|| format!("Línia {line}: el vector '{v}' no està declarat"))
}

fn var(map: &HashMap<String, String>, v: &Var, line: usize) -> Result<Var, String> {
    Ok(match v {
        Var::Accept => Var::Accept,
        Var::Vec(n) => Var::Vec(vec_name(map, n, line)?),
    })
}

fn term(map: &HashMap<String, String>, t: &Term, line: usize) -> Result<Term, String> {
    Ok(match t {
        Term::Sym(s) => Term::Sym(s.clone()),
        Term::Read(v) => Term::Read(var(map, v, line)?),
    })
}

fn cond(map: &HashMap<String, String>, c: &Cond, line: usize) -> Result<Cond, String> {
    Ok(Cond { left: term(map, &c.left, line)?, negated: c.negated, right: term(map, &c.right, line)? })
}
