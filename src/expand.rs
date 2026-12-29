//! Crides a subprogrames (tema 2): `rutina1(v1,...,vh)` no és una crida en execució, és
//! substituir-la pel bloc principal de `rutina1`, canviant els seus vectors d'entrada per
//! `v1..vh` (per referència) i reanomenant-ne els interns si xoquen. `accepta` és compartida,
//! i també la pila (n'hi ha com a molt una).

use crate::parser::{Arg, Cond, Program, Stmt, Term, Var};
use std::collections::HashMap;

/// Retorna el programa `main` amb totes les crides expandides; els vectors interns i les
/// variables `simbol` de les rutines passen a ser del programa principal.
pub fn expand(progs: &[Program], main: usize) -> Result<Program, String> {
    for (i, p) in progs.iter().enumerate() {
        if progs[..i].iter().any(|q| q.name == p.name) {
            return Err(format!("Hi ha dos programes amb el nom '{}'", p.name));
        }
    }
    let m = &progs[main];
    let own: Vec<String> = m.inputs.iter().chain(&m.locals).chain(&m.symbols).chain(&m.stack).cloned().collect();
    let mut x = Expander {
        progs,
        names: own.clone(),
        locals: m.locals.clone(),
        symbols: m.symbols.clone(),
        stack: m.stack.clone(),
        call_stack: vec![],
    };
    let map: HashMap<String, String> = own.iter().map(|n| (n.clone(), n.clone())).collect();
    let body = x.inline(m, &map)?;
    Ok(Program {
        name: m.name.clone(),
        inputs: m.inputs.clone(),
        locals: x.locals,
        symbols: x.symbols,
        stack: x.stack,
        body,
        end_line: m.end_line,
    })
}

struct Expander<'a> {
    progs: &'a [Program],
    /// Tots els noms usats al programa expandit.
    names: Vec<String>,
    locals: Vec<String>,
    symbols: Vec<String>,
    stack: Option<String>,
    call_stack: Vec<String>,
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
        self.call_stack.push(p.name.clone());
        let out = self.block(&p.body, map);
        self.call_stack.pop();
        out
    }

    fn block(&mut self, b: &[Stmt], map: &HashMap<String, String>) -> Result<Vec<Stmt>, String> {
        let mut out = Vec::new();
        for s in b {
            match s {
                Stmt::Call { name, args, line } => out.extend(self.call(name, args, *line, map)?),
                s => out.push(stmt(self, s, map)?),
            }
        }
        Ok(out)
    }

    fn call(&mut self, name: &str, args: &[Arg], line: usize, map: &HashMap<String, String>) -> Result<Vec<Stmt>, String> {
        let Some(callee) = self.progs.iter().find(|p| p.name == name) else {
            return Err(format!("Línia {line}: no hi ha cap programa anomenat '{name}'"));
        };
        if self.call_stack.iter().any(|n| n == name) {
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
                Arg::Vec(v) => rename(map, v, line)?,
                // Un terme (tema 5: `estat_seg(estat, llegir(ent))`) es copia a una variable
                // `simbol` nova abans del cos de la rutina.
                Arg::Term(t) => {
                    let tmp = self.fresh("_arg");
                    self.symbols.push(tmp.clone());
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
            let f = self.fresh(l);
            self.locals.push(f.clone());
            inner.insert(l.clone(), f);
        }
        for l in &callee.symbols {
            let f = self.fresh(l);
            self.symbols.push(f.clone());
            inner.insert(l.clone(), f);
        }
        // La pila de la rutina és la pila (única) del programa.
        if let Some(st) = &callee.stack {
            let main = match &self.stack {
                Some(m) => m.clone(),
                None => {
                    let f = self.fresh(st);
                    self.stack = Some(f.clone());
                    f
                }
            };
            inner.insert(st.clone(), main);
        }
        out.extend(self.inline(callee, &inner)?);
        Ok(out)
    }
}

fn stmt(x: &mut Expander, s: &Stmt, map: &HashMap<String, String>) -> Result<Stmt, String> {
    Ok(match s {
        Stmt::Right { vec, line } => Stmt::Right { vec: rename(map, vec, *line)?, line: *line },
        Stmt::Left { vec, line } => Stmt::Left { vec: rename(map, vec, *line)?, line: *line },
        Stmt::Write { target, term: t, line } => Stmt::Write {
            target: var(map, target, *line)?,
            term: term(map, t, *line)?,
            line: *line,
        },
        Stmt::If { cond: c, then, els, line, end_line } => Stmt::If {
            cond: cond(map, c, *line)?,
            then: x.block(then, map)?,
            els: match els {
                Some((l, b)) => Some((*l, x.block(b, map)?)),
                None => None,
            },
            line: *line,
            end_line: *end_line,
        },
        Stmt::While { cond: c, body, line, end_line } => Stmt::While {
            cond: cond(map, c, *line)?,
            body: x.block(body, map)?,
            line: *line,
            end_line: *end_line,
        },
        Stmt::Branch { blocks, end_line } => Stmt::Branch {
            blocks: blocks.iter().map(|(l, b)| Ok((*l, x.block(b, map)?))).collect::<Result<_, String>>()?,
            end_line: *end_line,
        },
        Stmt::Push { stack, term: t, line } => {
            Stmt::Push { stack: rename(map, stack, *line)?, term: term(map, t, *line)?, line: *line }
        }
        Stmt::Pop { stack, line } => Stmt::Pop { stack: rename(map, stack, *line)?, line: *line },
        Stmt::PushWord { stack, word, line } => {
            Stmt::PushWord { stack: rename(map, stack, *line)?, word: word.clone(), line: *line }
        }
        Stmt::Call { .. } => unreachable!(),
    })
}

fn rename(map: &HashMap<String, String>, v: &str, line: usize) -> Result<String, String> {
    map.get(v).cloned().ok_or_else(|| format!("Línia {line}: '{v}' no està declarat"))
}

fn var(map: &HashMap<String, String>, v: &Var, line: usize) -> Result<Var, String> {
    Ok(match v {
        Var::Accept => Var::Accept,
        Var::Vec(n) => Var::Vec(rename(map, n, line)?),
    })
}

fn term(map: &HashMap<String, String>, t: &Term, line: usize) -> Result<Term, String> {
    Ok(match t {
        Term::Sym(s) => Term::Sym(s.clone()),
        Term::Read(v) => Term::Read(var(map, v, line)?),
        Term::Top(p) => Term::Top(rename(map, p, line)?),
    })
}

fn cond(map: &HashMap<String, String>, c: &Cond, line: usize) -> Result<Cond, String> {
    let b = |c: &Cond| cond(map, c, line).map(Box::new);
    Ok(match c {
        Cond::Cmp { left, negated, right } => {
            Cond::Cmp { left: term(map, left, line)?, negated: *negated, right: term(map, right, line)? }
        }
        Cond::Empty(p) => Cond::Empty(rename(map, p, line)?),
        Cond::In(t, set) => Cond::In(term(map, t, line)?, set.clone()),
        Cond::Not(c) => Cond::Not(b(c)?),
        Cond::And(l, r) => Cond::And(b(l)?, b(r)?),
        Cond::Or(l, r) => Cond::Or(b(l)?, b(r)?),
    })
}
