use turing::machine::{Machine, RunEnd, Status};

fn example(name: &str) -> String {
    std::fs::read_to_string(format!("www/examples/{name}.tc")).unwrap()
}

fn run(src: &str, inputs: &[&str]) -> Machine {
    let mut m = Machine::new(turing::load(src).unwrap(), inputs).unwrap();
    assert!(matches!(m.run(100_000), RunEnd::Halted(_)));
    m
}

#[test]
fn dfa_program_with_term_argument() {
    let src = example("rec_finits_estats");
    for (w, ok) in [("", true), ("a", true), ("aaa", true), ("b", false), ("aab", false), ("ba", false)] {
        let st = run(&src, &[w]).status();
        assert_eq!(st == Status::Accepted, ok, "{w}");
    }
}

#[test]
fn expanded_listing_numbers_like_slides() {
    let c = turing::load(&example("rec_finits_estats")).unwrap();
    let expected = [
        "  escriure(estat, 0)",
        "  mentre llegir(ent) /= # fer",
        "    escriure(_arg, llegir(ent))",
        "    si llegir(estat) = 0 llavors",
        "      si llegir(_arg) = a llavors",
        "        escriure(estat, 0)",
        "      si_no",
        "        escriure(estat, 1)",
        "      fsi",
        "    si_no",
        "      escriure(estat, 1)",
        "    fsi",
        "    dreta(ent)",
        "  fmentre",
        "  si llegir(estat) = 0 llavors",
        "    escriure(accepta, 1)",
        "  fsi",
        "fi",
    ];
    assert_eq!(c.text, expected);
    // Les línies inlined apunten al codi de la rutina dins el fitxer (per ressaltar-lo).
    assert_eq!(c.src_lines[4], 4);
    assert_eq!(turing::compile::header(&c), ["programa rec_finits_estats(ent)", "estat: vector", "_arg: simbol"]);
}

#[test]
fn calls_share_vectors_by_reference_and_rename_locals() {
    let src = example("copiar_i_doblar");
    let c = turing::load(&src).unwrap();
    // `v` de doblar és nou; les dues crides a copiar no en tenen.
    assert_eq!(c.vectors, ["ent", "c1", "c2", "v"]);
    let m = run(&src, &["101"]);
    assert_eq!(m.status(), Status::Accepted);
    let tapes: Vec<String> = m.config.tapes.iter().map(|t| t.cells.concat()).collect();
    assert_eq!(tapes[..3], ["101", "101", "101101"]);
}

#[test]
fn local_name_clash_is_renamed() {
    let src = "programa r(a)\nv: vector\n escriure(v, 1)\n escriure(a, llegir(v))\nfi\n\
               programa p(x)\nv: vector\n escriure(v, 0)\n r(x)\n r(x)\nfi";
    let c = turing::load(src).unwrap();
    assert_eq!(c.vectors, ["x", "v", "v_2", "v_3"]);
    let m = run(src, &[""]);
    assert_eq!(m.config.to_string(), "(6, 1, 1, 0, 1, 1, 1, 1, 1, 0)");
}

#[test]
fn main_program_can_be_chosen() {
    let (c, names) = turing::load_main(&example("copiar_i_doblar"), "doblar").unwrap();
    assert_eq!(names, ["copiar", "doblar", "prova"]);
    assert_eq!(c.name, "doblar");
}

#[test]
fn call_errors() {
    let err = |src: &str| turing::load(src).unwrap_err();
    assert_eq!(err("programa p(a)\n q(a)\nfi"), "Línia 2: no hi ha cap programa anomenat 'q'");
    assert!(err("programa q(a)\n p(a)\nfi\nprograma p(a)\n q(a)\nfi").contains("crida recursiva a 'p'"));
    assert!(err("programa q(a, b)\nfi\nprograma p(a)\n q(a)\nfi").contains("'q' té 2 vectors d'entrada, però se n'hi passen 1"));
    assert!(err("programa q(a, b)\nfi\nprograma p(a)\n q(a, a)\nfi").contains("es passa dues vegades"));
    assert!(err("programa q(a)\nfi\nprograma p(a)\n q(z)\nfi").contains("Línia 4: 'z' no està declarat"));
    assert!(err("programa p(a)\nfi\nprograma p(a)\nfi").contains("dos programes amb el nom 'p'"));
}
