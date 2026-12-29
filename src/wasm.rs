//! API per a la pàgina web. Tot surt com a JSON (String) perquè el JS només pinti.

use crate::compile::Compiled;
use crate::machine::{Config, Machine, Status};
use crate::nondet::{Kind, Tree, TreeStatus};
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Session {
    prog: Option<Compiled>,
    m: Option<Machine>,
    /// Programes amb `ramificar`: arbre de fils (tema 3).
    t: Option<Tree>,
    selected: usize,
    max_steps: usize,
}

impl Default for Session {
    fn default() -> Self {
        Session { prog: None, m: None, t: None, selected: 0, max_steps: 100_000 }
    }
}

/// Files de l'esquema de l'arbre que s'envien a la pàgina.
const MAX_OUTLINE: usize = 300;
const MAX_PATH: usize = 1000;

#[wasm_bindgen]
impl Session {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Session {
        Session::default()
    }

    /// Compila el codi amb `main` com a principal ("" = el darrer). `{"error": ...}` o
    /// `{"name", "programs", "inputs", "locals", "symbols", "stack", "warnings", "positions",
    /// "header", "text", "nondet"}`, on `positions[k]` és la línia del fitxer i `text[k]` el
    /// text expandit de la posició k+1.
    pub fn load(&mut self, src: &str, main: &str) -> String {
        self.reset();
        self.prog = None;
        match crate::load_main(src, main) {
            Err(e) => json!({ "error": e }).to_string(),
            Ok((p, programs)) => {
                let n_vec = p.vectors.len() - p.n_symbols;
                let out = json!({
                    "name": p.name,
                    "programs": programs,
                    "inputs": p.vectors[..p.n_inputs],
                    "locals": p.vectors[p.n_inputs..n_vec],
                    "symbols": p.vectors[n_vec..],
                    "stack": p.stack,
                    "warnings": p.warnings,
                    "positions": p.src_lines,
                    "header": crate::compile::header(&p),
                    "text": p.text,
                    "nondet": p.is_nondeterministic(),
                });
                self.prog = Some(p);
                out.to_string()
            }
        }
    }

    /// Límit de passos (determinista) o de nodes de l'arbre (indeterminista).
    pub fn set_max_steps(&mut self, n: usize) {
        self.max_steps = n;
    }

    /// Crea la configuració inicial. Retorna un missatge d'error o "".
    pub fn start(&mut self, inputs: Vec<String>) -> String {
        let Some(p) = &self.prog else { return "No hi ha cap programa carregat".into() };
        let ins: Vec<&str> = inputs.iter().map(|s| s.trim()).collect();
        let r = if p.is_nondeterministic() {
            Tree::new(p.clone(), &ins).map(|t| self.t = Some(t))
        } else {
            Machine::new(p.clone(), &ins).map(|m| self.m = Some(m))
        };
        self.selected = 0;
        r.err().unwrap_or_default()
    }

    /// Fa fins a `k` passos (en un arbre, `k` nivells). `{"rows": [configuracions noves], "state"}`;
    /// en un arbre `rows` és buit i la derivació del fil triat va a `state.tree.path`.
    pub fn steps(&mut self, k: usize) -> String {
        let mut rows = Vec::new();
        if let Some(m) = &mut self.m {
            for _ in 0..k {
                if m.history.len() >= self.max_steps || !m.step() {
                    break;
                }
                rows.push(row(m.history.len(), &m.config, &m.prog));
            }
        }
        if let Some(t) = &mut self.t {
            for _ in 0..k {
                if t.nodes.len() >= self.max_steps || !t.step() {
                    break;
                }
            }
            self.selected = default_selection(t);
        }
        json!({ "rows": rows, "state": self.state_value() }).to_string()
    }

    pub fn undo(&mut self) -> String {
        if let Some(m) = &mut self.m {
            m.undo();
        }
        if let Some(t) = &mut self.t {
            t.undo();
            self.selected = default_selection(t);
        }
        self.state()
    }

    /// Tria el fil (node de l'arbre) que es mostra.
    pub fn select(&mut self, id: usize) -> String {
        if self.t.as_ref().is_some_and(|t| id < t.nodes.len()) {
            self.selected = id;
        }
        self.state()
    }

    pub fn reset(&mut self) {
        self.m = None;
        self.t = None;
    }

    pub fn state(&self) -> String {
        self.state_value().to_string()
    }
}

fn row(k: usize, c: &Config, p: &Compiled) -> Value {
    json!({ "k": k, "config": c.to_string(), "n": c.n, "src_line": p.src_lines[c.n - 1] })
}

/// El fil acceptador, si n'hi ha; si no, el primer fil viu; si no, el darrer node.
fn default_selection(t: &Tree) -> usize {
    t.accepted()
        .or_else(|| t.nodes.iter().position(|n| n.kind == Kind::Live))
        .unwrap_or(t.nodes.len() - 1)
}

fn kind_str(k: Kind) -> &'static str {
    match k {
        Kind::Live => "live",
        Kind::Expanded => "branch",
        Kind::Halted(Status::Accepted) => "accepted",
        Kind::Halted(Status::Error) => "error",
        Kind::Halted(_) => "rejected",
        Kind::Repeated { cycle: true } => "cycle",
        Kind::Repeated { cycle: false } => "merge",
    }
}

/// Configuració concreta a pintar: cintes, pila, accepta i la fila de derivació.
fn config_value(k: usize, c: &Config, p: &Compiled) -> Value {
    let tapes: Vec<Value> = c
        .tapes
        .iter()
        .enumerate()
        .map(|(j, t)| json!({ "name": p.vectors[j], "local": j >= p.n_inputs, "fixed": t.fixed, "cells": t.cells, "ptr": t.ptr }))
        .collect();
    let mut v = row(k, c, p);
    v["accept"] = c.r.clone().into();
    v["tapes"] = tapes.into();
    v["stack"] = json!(c.stack);
    v
}

/// Esquema de l'arbre: només l'arrel, els punts de ramificació i les fulles; les cadenes
/// d'un sol fill es mostren com una fila (la del seu darrer node).
fn outline(t: &Tree) -> Value {
    let visible = |i: usize| i == 0 || t.nodes[i].children.len() != 1;
    let rows: Vec<Value> = (0..t.nodes.len())
        .filter(|&i| visible(i))
        .take(MAX_OUTLINE)
        .map(|i| {
            let n = &t.nodes[i];
            let mut parent = n.parent;
            while let Some(p) = parent.filter(|&p| !visible(p)) {
                parent = t.nodes[p].parent;
            }
            json!({ "id": i, "parent": parent, "depth": n.depth, "config": n.config.to_string(), "kind": kind_str(n.kind) })
        })
        .collect();
    let total = (0..t.nodes.len()).filter(|&i| visible(i)).count();
    json!({ "rows": rows, "hidden": total - rows.len() })
}

impl Session {
    fn state_value(&self) -> Value {
        if let Some(t) = &self.t {
            let node = &t.nodes[self.selected];
            let mut v = config_value(node.depth, &node.config, &t.prog);
            v["status"] = match t.status() {
                TreeStatus::Running if t.nodes.len() >= self.max_steps => "limit",
                TreeStatus::Running => "running",
                TreeStatus::Accepted => "accepted",
                TreeStatus::Rejected => "rejected",
                TreeStatus::Error => "error",
                TreeStatus::Loop => "loop",
            }
            .into();
            let path = t.path(self.selected);
            let from = path.len().saturating_sub(MAX_PATH);
            let path: Vec<Value> = path[from..].iter().map(|&i| row(t.nodes[i].depth, &t.nodes[i].config, &t.prog)).collect();
            v["k"] = t.level().into();
            if !matches!(node.kind, Kind::Live | Kind::Expanded) {
                v["number"] = json!(crate::numbers::computed(&t.prog, &t.nodes[0].config, &node.config));
            }
            v["tree"] = json!({
                "selected": self.selected,
                "selected_kind": kind_str(node.kind),
                "nodes": t.nodes.len(),
                "outline": outline(t),
                "path": path,
            });
            return v;
        }
        let Some(m) = &self.m else { return json!({ "status": "idle" }) };
        let mut v = config_value(m.history.len(), &m.config, &m.prog);
        v["status"] = match m.status() {
            Status::Running if m.history.len() >= self.max_steps => "limit",
            Status::Running => "running",
            Status::Accepted => "accepted",
            Status::Rejected => "rejected",
            Status::Error => "error",
        }
        .into();
        if m.status() != Status::Running {
            let start = m.history.first().unwrap_or(&m.config);
            v["number"] = json!(crate::numbers::computed(&m.prog, start, &m.config));
        }
        v
    }
}

/// Decimal → `<n>` (tema 2): `{"code"}` o `{"error"}`.
#[wasm_bindgen]
pub fn to_code(dec: &str) -> String {
    fa_json(crate::numbers::encode(dec).map(|code| json!({ "code": code })))
}

// ── Mode lot (tema 4) ──

/// Executa el programa sobre una llista d'entrades (vegeu `batch::parse_list`) o, si
/// `all`, sobre totes les paraules de Σ* de longitud ≤ `n` (`alphabet`: símbols separats per
/// espais o comes). `budget` és el límit de passos (de
/// configuracions, en un programa indeterminista) de cada execució.
/// `{"error"}` o `{"rows": [{inputs, len, steps|null, result}], "worst": [{n, steps|null}], "svg"}`.
#[wasm_bindgen]
pub fn batch(src: &str, main: &str, all: bool, list: &str, alphabet: &str, n: usize, budget: usize) -> String {
    fa_json(batch_value(src, main, all, list, alphabet, n, budget))
}

fn batch_value(src: &str, main: &str, all: bool, list: &str, alphabet: &str, n: usize, budget: usize) -> Result<Value, String> {
    use crate::batch;
    let (prog, _) = crate::load_main(src, main)?;
    let inputs = if all {
        let sigma: Vec<String> = alphabet.split(|c: char| c.is_whitespace() || c == ',').filter(|s| !s.is_empty()).map(String::from).collect();
        batch::all_words(&sigma, prog.n_inputs, n)?
    } else {
        batch::parse_list(list, prog.n_inputs)?
    };
    let mut runs = vec![];
    for w in &inputs {
        let w: Vec<&str> = w.iter().map(String::as_str).collect();
        runs.push(batch::run(&prog, &w, budget.max(1))?);
    }
    let rows: Vec<Value> = runs
        .iter()
        .map(|r| {
            let inputs: Vec<&str> = r.inputs.iter().map(|w| if w.is_empty() { "λ" } else { w }).collect();
            let result = match r.result {
                Status::Accepted => "accepted",
                Status::Rejected => "rejected",
                Status::Error => "error",
                Status::Running => "limit",
            };
            json!({ "inputs": inputs.join(", "), "len": r.len, "steps": r.steps, "result": result })
        })
        .collect();
    let worst = batch::worst(&runs);
    let svg = batch::chart(&worst);
    let worst: Vec<Value> = worst.iter().map(|(n, t)| json!({ "n": n, "steps": t })).collect();
    Ok(json!({ "rows": rows, "worst": worst, "svg": svg }))
}

// ── Autòmats finits (pestanya «Autòmats»): funcions sense estat sobre el text ──

fn find<'a>(all: &'a [crate::automata::Fa], name: &str) -> Result<&'a crate::automata::Fa, String> {
    all.iter().find(|f| f.name == name).ok_or_else(|| format!("No hi ha cap autòmat anomenat '{name}'"))
}

fn fa_json(r: Result<Value, String>) -> String {
    r.unwrap_or_else(|e| json!({ "error": e })).to_string()
}

/// `{"automata": [{name, states, alphabet, initials, finals, deterministic, complete, svg}]}`.
#[wasm_bindgen]
pub fn fa_parse(src: &str) -> String {
    use crate::automata::{parse, svg};
    fa_json(parse(src).map(|all| {
        let list: Vec<Value> = all
            .iter()
            .map(|f| {
                let names = |s: &crate::automata::Set| s.iter().map(|&i| f.states[i].clone()).collect::<Vec<_>>();
                json!({
                    "name": f.name, "states": f.states, "alphabet": f.alphabet,
                    "initials": names(&f.initials), "finals": names(&f.finals),
                    "deterministic": f.is_deterministic(), "complete": f.is_complete(), "svg": svg(f),
                })
            })
            .collect();
        json!({ "automata": list })
    }))
}

/// Construcció `op` (det, comp, trans, plus, estrella, unio, inter, concat) sobre `a` (i `b`).
/// Retorna `{"name", "text"}` amb el nou autòmat en format de text.
#[wasm_bindgen]
pub fn fa_op(src: &str, op: &str, a: &str, b: &str) -> String {
    use crate::automata::*;
    fa_json((|| {
        let all = parse(src)?;
        let names: Vec<String> = all.iter().map(|f| f.name.clone()).collect();
        let x = find(&all, a)?;
        let name = |base: String| fresh(&names, &base);
        let r = match op {
            "det" => determinize(x, &name(format!("det_{a}"))),
            "comp" => complement(x, &name(format!("comp_{a}")))?,
            "trans" => transpose(x, &name(format!("trans_{a}"))),
            "plus" => plus(x, &name(format!("plus_{a}"))),
            "estrella" => star(x, &name(format!("estrella_{a}"))),
            _ => {
                let y = find(&all, b)?;
                match op {
                    "unio" => union(x, y, &name(format!("unio_{a}_{b}"))),
                    "inter" => intersection(x, y, &name(format!("inter_{a}_{b}"))),
                    "concat" => concat(x, y, &name(format!("concat_{a}_{b}"))),
                    _ => return Err(format!("Operació desconeguda '{op}'")),
                }
            }
        };
        Ok(json!({ "name": r.name, "text": print(&r) }))
    })())
}

/// Expressió regular → AFN. `{"name", "text"}`.
#[wasm_bindgen]
pub fn fa_from_regex(src: &str, re: &str) -> String {
    use crate::automata::*;
    fa_json((|| {
        let r = crate::regex::parse(re)?;
        let names: Vec<String> = parse(src).map(|all| all.into_iter().map(|f| f.name).collect()).unwrap_or_default();
        let f = from_regex(&r, &fresh(&names, "ER"));
        Ok(json!({ "name": f.name, "text": format!("-- {re}\n{}", print(&f)) }))
    })())
}

/// AFN → expressió regular. `{"equations": [...], "regex"}`.
#[wasm_bindgen]
pub fn fa_to_regex(src: &str, a: &str) -> String {
    fa_json((|| {
        let all = crate::automata::parse(src)?;
        let (eqs, re) = crate::automata::to_regex(find(&all, a)?);
        Ok(json!({ "equations": eqs, "regex": re.to_string() }))
    })())
}

/// Simulació sobre `w`: `{"rows": [{"states": [índexs], "set", "rest"}], "accepted"}`.
#[wasm_bindgen]
pub fn fa_trace(src: &str, a: &str, w: &str) -> String {
    fa_json((|| {
        let all = crate::automata::parse(src)?;
        let f = find(&all, a)?;
        if let Some(c) = w.chars().find(|c| !f.alphabet.contains(c)) {
            return Err(format!("'{c}' no és de l'alfabet de '{a}'"));
        }
        let rows: Vec<Value> = f
            .trace(w)
            .iter()
            .map(|(s, rest)| json!({ "states": s, "set": f.set_name(s), "rest": rest }))
            .collect();
        Ok(json!({ "rows": rows, "accepted": f.accepts(w), "deterministic": f.is_deterministic() }))
    })())
}

/// AFD → programa (tema 5). `{"code"}`.
#[wasm_bindgen]
pub fn fa_to_program(src: &str, a: &str) -> String {
    fa_json((|| {
        let all = crate::automata::parse(src)?;
        Ok(json!({ "code": crate::automata::to_program(find(&all, a)?)? }))
    })())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_flow() {
        let mut s = Session::new();
        let info: Value = serde_json::from_str(&s.load("programa p(a)\nb: vector\n dreta(a)\n escriure(accepta,1)\nfi", "")).unwrap();
        assert_eq!(info["inputs"], json!(["a"]));
        assert_eq!(info["locals"], json!(["b"]));
        assert_eq!(info["positions"], json!([3, 4, 5]));
        assert_eq!(s.start(vec!["10".into()]), "");
        let out: Value = serde_json::from_str(&s.steps(100)).unwrap();
        assert_eq!(out["rows"].as_array().unwrap().len(), 2);
        assert_eq!(out["state"]["status"], "accepted");
        assert_eq!(out["state"]["config"], "(3, 10, 2, λ, 1, 1)");
        let st: Value = serde_json::from_str(&s.undo()).unwrap();
        assert_eq!(st["k"], 1);
        assert!(s.load("programa", "").contains("error"));
    }

    #[test]
    fn step_limit() {
        let mut s = Session::new();
        s.load("programa p(a)\n mentre llegir(a)=# fer\n dreta(a)\n fmentre\nfi", "");
        s.set_max_steps(10);
        s.start(vec!["".into()]);
        let out: Value = serde_json::from_str(&s.steps(1000)).unwrap();
        assert_eq!(out["rows"].as_array().unwrap().len(), 10);
        assert_eq!(out["state"]["status"], "limit");
    }

    #[test]
    fn tree_session() {
        let mut s = Session::new();
        let info: Value = serde_json::from_str(&s.load("programa p(ent)\n ramificar\n dreta(ent)\n amb\n escriure(accepta,1)\n framificar\nfi", "")).unwrap();
        assert_eq!(info["nondet"], true);
        assert_eq!(s.start(vec!["".into()]), "");
        let out: Value = serde_json::from_str(&s.steps(10)).unwrap();
        let st = &out["state"];
        assert_eq!(st["status"], "accepted");
        assert_eq!(st["tree"]["selected_kind"], "accepted");
        assert_eq!(st["config"], "(6, λ, 1, 1)");
        let path: Vec<&str> = st["tree"]["path"].as_array().unwrap().iter().map(|r| r["config"].as_str().unwrap()).collect();
        assert_eq!(path, ["(1, λ, 1, 0)", "(4, λ, 1, 0)", "(5, λ, 1, 1)", "(6, λ, 1, 1)"]);
        // Esquema: arrel (ramifica) + dues fulles.
        let rows = st["tree"]["outline"]["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 3);
        assert!(rows[1..].iter().all(|r| r["parent"] == 0));
        let st: Value = serde_json::from_str(&s.select(0)).unwrap();
        assert_eq!(st["config"], "(1, λ, 1, 0)");
    }
}
