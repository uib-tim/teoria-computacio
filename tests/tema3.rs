use turing::machine::Status;
use turing::nondet::{Kind, Tree, TreeStatus};

fn example(name: &str) -> String {
    std::fs::read_to_string(format!("www/examples/{name}.tc")).unwrap()
}

fn tree(src: &str, w: &str) -> Tree {
    Tree::new(turing::load(src).unwrap(), &[w]).unwrap()
}

#[test]
fn branch_semantics_like_slides() {
    // C ⊢ Cj = (nj, α, i, r): només canvia la línia; amb → framificar; framificar → n+1.
    let src = "programa p(ent)\n ramificar\n dreta(ent)\n amb\n amb\n escriure(accepta,1)\n framificar\nfi";
    let c = turing::load(src).unwrap();
    assert_eq!(c.text, ["  ramificar", "    dreta(ent)", "  amb", "  amb", "    escriure(accepta, 1)", "  framificar", "fi"]);
    let mut t = Tree::new(c, &["1"]).unwrap();
    t.step();
    let level1: Vec<String> = t.nodes[1..].iter().map(|n| n.config.to_string()).collect();
    // S2 és buit: el seu fil va directament al framificar (posició 6).
    assert_eq!(level1, ["(2, 1, 1, 0)", "(6, 1, 1, 0)", "(5, 1, 1, 0)"]);
    assert_eq!(t.run(1000), TreeStatus::Accepted);
    let acc = t.accepted().unwrap();
    let path: Vec<String> = t.path(acc).iter().map(|&i| t.nodes[i].config.to_string()).collect();
    assert_eq!(path, ["(1, 1, 1, 0)", "(5, 1, 1, 0)", "(6, 1, 1, 1)", "(7, 1, 1, 1)"]);
}

#[test]
fn union_accepts_even_if_one_branch_never_halts() {
    let src = example("rec_unio");
    for w in ["", "1", "11", "0", "01", "0110"] {
        assert_eq!(tree(&src, w).run(100_000), TreeStatus::Accepted, "{w}");
    }
    // 10: recL1 queda en bucle i recL2 rebutja → no s'atura.
    assert_eq!(tree(&src, "10").run(100_000), TreeStatus::Loop);
}

#[test]
fn generator_produces_every_word() {
    let mut t = tree(&example("generar_paraula"), "");
    for _ in 0..30 {
        t.step();
    }
    assert_eq!(t.status(), TreeStatus::Running, "l'arbre és infinit");
    let words: Vec<String> = t
        .nodes
        .iter()
        .filter(|n| n.kind == Kind::Halted(Status::Rejected))
        .map(|n| n.config.tapes[0].cells.concat())
        .collect();
    for w in ["", "0", "1", "00", "01", "10", "11", "010"] {
        assert!(words.contains(&w.to_string()), "falta '{w}'");
    }
}

#[test]
fn undo_restores_previous_level() {
    let mut t = tree(&example("generar_paraula"), "");
    for _ in 0..6 {
        t.step();
    }
    let snapshot: Vec<String> = t.nodes.iter().map(|n| n.config.to_string()).collect();
    t.step();
    t.step();
    assert!(t.undo() && t.undo());
    assert_eq!(t.nodes.iter().map(|n| n.config.to_string()).collect::<Vec<_>>(), snapshot);
    t.step();
    t.step();
    assert_eq!(t.level(), 8);
}

#[test]
fn all_threads_rejecting_and_errors() {
    let src = "programa p(ent)\n ramificar\n amb\n framificar\nfi";
    assert_eq!(tree(src, "").run(100), TreeStatus::Rejected);
    let src = "programa p(ent)\n esquerra(ent)\n ramificar\n esquerra(ent)\n amb\n esquerra(ent)\n framificar\nfi";
    assert_eq!(tree(src, "").run(100), TreeStatus::Error);
}

#[test]
fn deterministic_machine_refuses_branches() {
    let c = turing::load(&example("rec_unio")).unwrap();
    assert!(turing::machine::Machine::new(c, &["0"]).is_err());
}

#[test]
fn expanded_nodes_are_not_live() {
    let mut t = tree(&example("rec_unio"), "10");
    t.run(100_000);
    assert_eq!(t.nodes[0].kind, Kind::Expanded);
    assert!(t.nodes.iter().all(|n| n.kind != Kind::Live));
    t.undo();
    assert_eq!(t.status(), TreeStatus::Running);
    assert!(t.nodes.iter().any(|n| n.kind == Kind::Live));
    assert_eq!(t.run(100_000), TreeStatus::Loop);
}
