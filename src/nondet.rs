//! Programes indeterministes (tema 3): arbre de fils d'execució explorat en amplada.
//! Una paraula s'accepta si **algun** fil arriba a `(nF, ..., 1)`.

use crate::compile::Compiled;
use crate::machine::{initial, status, successors, Config, Status};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Fil viu: s'expandirà al pròxim nivell.
    Live,
    /// Ja expandit (té fills).
    Expanded,
    Halted(Status),
    /// La configuració ja apareix a l'arbre i no s'expandeix (el que en surt ja hi és).
    /// `cycle`: apareix al seu propi camí, és a dir, aquest fil no s'atura mai.
    Repeated { cycle: bool },
}

#[derive(Debug, Clone)]
pub struct Node {
    pub config: Config,
    pub parent: Option<usize>,
    pub depth: usize,
    pub children: Vec<usize>,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeStatus {
    Running,
    Accepted,
    /// Tots els fils s'han aturat sense acceptar.
    Rejected,
    /// Tots els fils han acabat en error.
    Error,
    /// No queda cap fil viu, però algun es repeteix: no s'atura mai.
    Loop,
}

pub struct Tree {
    pub prog: Compiled,
    pub nodes: Vec<Node>,
    frontier: Vec<usize>,
    /// Per desfer: (nombre de nodes, frontera) abans de cada nivell.
    history: Vec<(usize, Vec<usize>)>,
    // ponytail: totes les configuracions en memòria; podar per profunditat si cal anar més lluny.
    seen: HashSet<Config>,
    accepted: Option<usize>,
}

impl Tree {
    pub fn new(prog: Compiled, inputs: &[&str]) -> Result<Self, String> {
        let config = initial(&prog, inputs)?;
        let kind = node_kind(&prog, &config);
        let root = Node { config: config.clone(), parent: None, depth: 0, children: vec![], kind };
        let mut t = Tree {
            prog,
            nodes: vec![root],
            frontier: vec![],
            history: vec![],
            seen: HashSet::from([config]),
            accepted: None,
        };
        t.after_change();
        Ok(t)
    }

    /// Profunditat explorada (nombre de passos de derivació).
    pub fn level(&self) -> usize {
        self.history.len()
    }

    pub fn accepted(&self) -> Option<usize> {
        self.accepted
    }

    pub fn status(&self) -> TreeStatus {
        if self.accepted.is_some() {
            return TreeStatus::Accepted;
        }
        if !self.frontier.is_empty() {
            return TreeStatus::Running;
        }
        // Un repetit que no és cicle acaba igual que l'original: no compta.
        let leaves = || self.nodes.iter().filter(|n| n.children.is_empty() && n.kind != Kind::Repeated { cycle: false });
        if leaves().any(|n| n.kind == Kind::Repeated { cycle: true }) {
            TreeStatus::Loop
        } else if leaves().all(|n| n.kind == Kind::Halted(Status::Error)) {
            TreeStatus::Error
        } else {
            TreeStatus::Rejected
        }
    }

    /// Fa un pas a tots els fils vius. `false` si ja no n'hi ha o ja s'ha acceptat.
    pub fn step(&mut self) -> bool {
        if self.status() != TreeStatus::Running {
            return false;
        }
        self.history.push((self.nodes.len(), self.frontier.clone()));
        for id in std::mem::take(&mut self.frontier) {
            self.nodes[id].kind = Kind::Expanded;
            for c in successors(&self.prog, &self.nodes[id].config) {
                let kind = if self.seen.insert(c.clone()) {
                    node_kind(&self.prog, &c)
                } else {
                    Kind::Repeated { cycle: self.path(id).iter().any(|&a| self.nodes[a].config == c) }
                };
                let child = self.nodes.len();
                let depth = self.nodes[id].depth + 1;
                self.nodes.push(Node { config: c, parent: Some(id), depth, children: vec![], kind });
                self.nodes[id].children.push(child);
            }
        }
        self.after_change();
        true
    }

    pub fn undo(&mut self) -> bool {
        let Some((len, frontier)) = self.history.pop() else { return false };
        self.nodes.truncate(len);
        for n in &mut self.nodes {
            n.children.retain(|&c| c < len);
        }
        self.seen = self.nodes.iter().filter(|n| !matches!(n.kind, Kind::Repeated { .. })).map(|n| n.config.clone()).collect();
        for &id in &frontier {
            self.nodes[id].kind = Kind::Live;
        }
        self.after_change();
        true
    }

    /// Fa nivells fins que s'acaba o se superen `max_nodes` nodes.
    pub fn run(&mut self, max_nodes: usize) -> TreeStatus {
        while self.nodes.len() < max_nodes && self.step() {}
        self.status()
    }

    /// Camí des de l'arrel fins a `id`: la derivació d'aquest fil.
    pub fn path(&self, id: usize) -> Vec<usize> {
        let mut p = vec![id];
        while let Some(parent) = self.nodes[*p.last().unwrap()].parent {
            p.push(parent);
        }
        p.reverse();
        p
    }

    fn after_change(&mut self) {
        let first_level = self.history.last().map_or(0, |h| h.0);
        self.frontier = (first_level..self.nodes.len()).filter(|&i| self.nodes[i].kind == Kind::Live).collect();
        self.accepted = self.nodes.iter().position(|n| n.kind == Kind::Halted(Status::Accepted));
    }
}

fn node_kind(prog: &Compiled, c: &Config) -> Kind {
    match status(prog, c) {
        Status::Running => Kind::Live,
        s => Kind::Halted(s),
    }
}
