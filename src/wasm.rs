//! API per a la pàgina web. Tot surt com a JSON (String) perquè el JS només pinti.

use crate::compile::Compiled;
use crate::machine::{Config, Machine, Status};
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Session {
    prog: Option<Compiled>,
    m: Option<Machine>,
    max_steps: usize,
}

impl Default for Session {
    fn default() -> Self {
        Session { prog: None, m: None, max_steps: 100_000 }
    }
}

#[wasm_bindgen]
impl Session {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Session {
        Session::default()
    }

    /// Compila el codi amb `main` com a principal ("" = el darrer). `{"error": ...}` o
    /// `{"name", "programs", "inputs", "locals", "positions", "header", "text"}`, on
    /// `positions[k]` és la línia del fitxer i `text[k]` el text expandit de la posició k+1.
    pub fn load(&mut self, src: &str, main: &str) -> String {
        self.m = None;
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
                });
                self.prog = Some(p);
                out.to_string()
            }
        }
    }

    pub fn set_max_steps(&mut self, n: usize) {
        self.max_steps = n;
    }

    /// Crea la configuració inicial. Retorna un missatge d'error o "".
    pub fn start(&mut self, inputs: Vec<String>) -> String {
        let Some(p) = &self.prog else { return "No hi ha cap programa carregat".into() };
        let ins: Vec<&str> = inputs.iter().map(|s| s.trim()).collect();
        match Machine::new(p.clone(), &ins) {
            Ok(m) => {
                self.m = Some(m);
                String::new()
            }
            Err(e) => e,
        }
    }

    /// Fa fins a `k` passos. `{"rows": [configuracions noves], "state": ...}`.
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
        json!({ "rows": rows, "state": self.state_value() }).to_string()
    }

    pub fn undo(&mut self) -> String {
        if let Some(m) = &mut self.m {
            m.undo();
        }
        self.state()
    }

    pub fn reset(&mut self) {
        self.m = None;
    }

    pub fn state(&self) -> String {
        self.state_value().to_string()
    }
}

fn row(k: usize, c: &Config, p: &Compiled) -> Value {
    json!({ "k": k, "config": c.to_string(), "n": c.n, "src_line": p.src_lines[c.n - 1] })
}

impl Session {
    fn state_value(&self) -> Value {
        let Some(m) = &self.m else { return json!({ "status": "idle" }) };
        let status = match m.status() {
            Status::Running if m.history.len() >= self.max_steps => "limit",
            Status::Running => "running",
            Status::Accepted => "accepted",
            Status::Rejected => "rejected",
            Status::Error => "error",
        };
        let tapes: Vec<Value> = m
            .config
            .tapes
            .iter()
            .enumerate()
            .map(|(j, t)| {
                json!({ "name": m.prog.vectors[j], "local": j >= m.prog.n_inputs, "fixed": t.fixed, "cells": t.cells, "ptr": t.ptr })
            })
            .collect();
        let mut v = row(m.history.len(), &m.config, &m.prog);
        v["status"] = status.into();
        v["accept"] = m.config.r.clone().into();
        v["tapes"] = tapes.into();
        v["stack"] = json!(m.config.stack);
        v
    }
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
}
