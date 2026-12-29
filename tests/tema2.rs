use turing::machine::{Machine, RunEnd, Status};

fn example(name: &str) -> String {
    std::fs::read_to_string(format!("www/examples/{name}.tc")).unwrap()
}

fn machine(name: &str, inputs: &[&str]) -> Machine {
    Machine::new(turing::load(&example(name)).unwrap(), inputs).unwrap()
}

/// Executa i retorna la derivació sencera `C0 ⊢ C1 ⊢ ...`.
fn derivation(m: &mut Machine) -> String {
    let mut v = vec![m.config.to_string()];
    while m.step() {
        v.push(m.config.to_string());
    }
    v.join(" ⊢ ")
}

fn tape(m: &Machine, j: usize) -> String {
    m.config.tapes[j].cells.concat()
}

#[test]
fn zeroperun_101_matches_slides() {
    // Transparència «derivació finita» del tema 2. La transparència repeteix per error la línia
    // `⊢ (11,111,3,0) ⊢ (12,111,3,0) ⊢ (13,111,4,0) ⊢ (11,111,4,0)`; aquí no hi és.
    let expected = "(1, 101, 1, 0) ⊢ (2, 101, 1, 0) ⊢ (3, 101, 2, 0) ⊢ (1, 101, 2, 0) ⊢ (4, 101, 2, 0) \
        ⊢ (7, 101, 2, 0) ⊢ (8, 101, 2, 0) ⊢ (9, 111, 2, 0) ⊢ (10, 111, 3, 0) \
        ⊢ (11, 111, 3, 0) ⊢ (12, 111, 3, 0) ⊢ (13, 111, 4, 0) ⊢ (11, 111, 4, 0) \
        ⊢ (14, 111, 4, 0) ⊢ (15, 111, 4, 0) ⊢ (16, 111, 3, 0) ⊢ (17, 111, 3, 0) \
        ⊢ (18, 111, 3, 0) ⊢ (19, 111, 2, 0) ⊢ (17, 111, 2, 0) ⊢ (18, 111, 2, 0) \
        ⊢ (19, 111, 1, 0) ⊢ (17, 111, 1, 0) ⊢ (18, 111, 1, 0) ⊢ (19, 111, 0, 0) \
        ⊢ (17, 111, 0, 0) ⊢ (20, 111, 0, 0) ⊢ (21, 111, 0, 0) ⊢ (22, 111, 1, 0) \
        ⊢ (23, 111, 1, 1) ⊢ (24, 111, 1, 1)";
    let mut m = machine("zeroperun", &["101"]);
    assert_eq!(derivation(&mut m), expected);
    assert_eq!(m.status(), Status::Accepted);
}

#[test]
fn zeroperun_language() {
    for w in ["0", "101", "111011", "111011111"] {
        assert_eq!(machine("zeroperun", &[w]).run(10_000), RunEnd::Halted(Status::Accepted), "{w}");
    }
    // 111: «derivació infinita», el punter avança cap a la dreta per sempre.
    assert_eq!(machine("zeroperun", &["111"]).run(10_000), RunEnd::StepLimit);
}

#[test]
fn perdos_doubles() {
    for (x, y) in [("11", "011"), ("011011", "0011011"), ("1", "01")] {
        let mut m = machine("perdos", &[x]);
        assert_eq!(m.run(10_000), RunEnd::Halted(Status::Accepted));
        assert_eq!((tape(&m, 0), m.config.tapes[0].ptr), (y.to_string(), 1));
    }
}

#[test]
fn doblar_writes_ww() {
    let mut m = machine("doblar", &["0110"]);
    assert_eq!(m.run(10_000), RunEnd::Halted(Status::Accepted));
    assert_eq!(tape(&m, 0), "01100110");
    assert_eq!(m.config.tapes[0].ptr, 1);
    assert!(m.config.to_string().starts_with("(22, 01100110, 1, 0110, "));
}

#[test]
fn copiar_copies_and_parks() {
    let mut m = machine("copiar", &["1101", ""]);
    assert_eq!(m.run(10_000), RunEnd::Halted(Status::Rejected));
    assert_eq!(m.config.to_string(), "(14, 1101, 1, 1101, 1, 0)");
}

#[test]
fn successor_steps() {
    // Tema 4: 7n + 9 passes comptant la instrucció fi, és a dir 7n + 8 passos ⊢.
    for (x, y, n) in [("0", "1", 0), ("011", "111", 0), ("1101", "0011", 2), ("111", "0001", 3)] {
        let mut m = machine("successor", &[x]);
        assert_eq!(m.run(10_000), RunEnd::Halted(Status::Accepted));
        assert_eq!(tape(&m, 0), y);
        assert_eq!(m.history.len(), 7 * n + 8, "{x}");
    }
}

#[test]
fn left_at_cell_zero_is_error() {
    let src = "programa p(ent)\n esquerra(ent)\n esquerra(ent)\n escriure(accepta,1)\nfi";
    let mut m = Machine::new(turing::load(src).unwrap(), &["1"]).unwrap();
    assert_eq!(derivation(&mut m), "(1, 1, 1, 0) ⊢ (2, 1, 0, 0) ⊢ (4, 1, 0, e)");
    assert_eq!(m.status(), Status::Error);
}

#[test]
fn write_beyond_end_pads_with_blanks_and_cell_zero_is_fixed() {
    let src = "programa p(ent)\n dreta(ent)\n dreta(ent)\n escriure(ent,0)\n \
               esquerra(ent)\n esquerra(ent)\n esquerra(ent)\n escriure(ent,1)\nfi";
    let mut m = Machine::new(turing::load(src).unwrap(), &["1"]).unwrap();
    m.run(100);
    assert_eq!(m.config.to_string(), "(8, 1#0, 0, 0)");
}

#[test]
fn if_else_and_symbols() {
    let src = "programa p(ent)\n si llegir(ent)=$ llavors\n escriure(accepta,1)\n si_no\n \
               escriure(accepta,p0)\n fsi\nfi";
    let prog = turing::load(src).unwrap();
    let mut m = Machine::new(prog.clone(), &["$"]).unwrap();
    assert_eq!(derivation(&mut m), "(1, $, 1, 0) ⊢ (2, $, 1, 0) ⊢ (3, $, 1, 1) ⊢ (5, $, 1, 1) ⊢ (6, $, 1, 1)");
    let mut m = Machine::new(prog, &["a"]).unwrap();
    assert_eq!(derivation(&mut m), "(1, a, 1, 0) ⊢ (4, a, 1, 0) ⊢ (5, a, 1, p0) ⊢ (6, a, 1, p0)");
}

#[test]
fn infinite_loop_detected() {
    let src = "programa p(ent)\n mentre llegir(ent)=# fer\n fmentre\nfi";
    let mut m = Machine::new(turing::load(src).unwrap(), &[""]).unwrap();
    assert_eq!(m.run(1000), RunEnd::Loop);
}

#[test]
fn undo_restores() {
    let mut m = machine("perdos", &["11"]);
    let c0 = m.config.clone();
    m.step();
    m.step();
    assert!(m.undo() && m.undo() && !m.undo());
    assert_eq!(m.config, c0);
}

#[test]
fn errors_in_catalan_with_line() {
    let e = turing::load("programa p(ent)\n dreta(x)\nfi").unwrap_err();
    assert_eq!(e, "Línia 2: 'x' no està declarat");
    let e = turing::load("programa p(ent)\n si llegir(ent) 1 llavors\n fsi\nfi").unwrap_err();
    assert!(e.starts_with("Línia 2: s'esperava '=', '/=' o 'dins'"), "{e}");
    let e = turing::load("programa p(ent)\n mentre llegir(ent)=1 fer\nfi").unwrap_err();
    assert!(e.starts_with("Línia 3: s'esperava 'fmentre'"), "{e}");
}

#[test]
fn input_cannot_contain_blank() {
    let prog = turing::load(&example("perdos")).unwrap();
    assert!(Machine::new(prog, &["1#1"]).is_err());
}

#[test]
fn computed_function_successor() {
    // successor computa f(x) = x + 1: (1, <x>, 1, 0) ⊢* (nF, <x+1>, 1, 1).
    use turing::numbers::{computed, encode};
    let p = turing::load(&std::fs::read_to_string("www/examples/successor.tc").unwrap()).unwrap();
    for x in [0u32, 1, 6, 7, 54, 1023] {
        let w = encode(&x.to_string()).unwrap();
        let mut m = Machine::new(p.clone(), &[&w]).unwrap();
        m.run(100_000);
        assert_eq!(computed(&p, &m.history[0], &m.config).unwrap(), format!("f({x}) = {}", x + 1));
    }
    // Sense aparcar el punter no és la configuració (nF, <y>, 1, 1).
    let p = turing::load("programa p(ent)\n dreta(ent)\n escriure(accepta,1)\nfi").unwrap();
    let mut m = Machine::new(p.clone(), &["1"]).unwrap();
    m.run(100);
    assert!(computed(&p, &m.history[0], &m.config).unwrap().contains("no és aparcat (i = 2)"));
}
