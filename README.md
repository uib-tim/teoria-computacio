# Teoria de la Computació · Simulador

Simulador web per executar pas a pas els programes i els autòmats de l'assignatura
**21710 Teoria de la Computació** (UIB, 2n d'Enginyeria Informàtica).

**▶ https://uib-tim.github.io/teoria-computacio/**

Funciona al navegador, sense instal·lar res. La lògica està escrita en Rust i compilada a
WebAssembly.

## Què permet fer

**Programes** (el llenguatge dels apunts: `programa … fi`, `dreta`, `esquerra`, `escriure`,
`llegir`, `si`, `mentre`…)

- Executar-los pas a pas, desfer passos i veure la derivació `(n, α, i, r) ⊢ …` amb la mateixa
  numeració de línies que als apunts.
- Programes d'un o de diversos vectors, sobre qualsevol alfabet.
- Crides a subprogrames, que se substitueixen pel cos de la rutina abans d'executar (també es pot
  veure el programa expandit).
- Programes indeterministes amb `ramificar … amb … framificar`: arbre de fils d'execució.
- Autòmats amb pila (`pila : tipus_pila`, `empilar`, `desempilar`, `cim`, `buida`…) i condicions
  compostes (`i`, `o`, `no`, `dins {…}`).
- Nombres: convertir de decimal al codi `<n>` i veure l'aplicació computada `f(x) = y`.
- Mode lot: executar el programa sobre moltes entrades i obtenir el gràfic de t(n), la
  complexitat en temps del pitjor cas.
- Inclou els exemples dels apunts (`zeroperun`, `successor`, `rec_anbn`, `rec_w2wt`…), que es
  poden carregar des del desplegable.

**Autòmats finits** (pestanya «Autòmats finits»)

- AFD i AFN escrits en un format de text senzill, amb el diagrama dibuixat automàticament.
- Simulació pas a pas d'una paraula.
- Construccions: determinització, complementari, unió, intersecció, concatenació, estrella de
  Kleene i transposat.
- Expressions regulars: d'expressió a AFN, i d'autòmat a expressió amb el lema d'Arden.
- Exportació d'un AFD com a programa (`rec_finits_estats` + `estat_seg`).

## Exemple

```
programa zeroperun(ent)
  mentre llegir(ent)=1 fer
    dreta(ent)
  fmentre
  ...
fi
```

Escriu `101` com a entrada de `ent` i prem **Pas** o **Executar**.

```
automat A
inicials: q0
finals: q1
q0 a -> q0
q0 b -> q1
q1 a,b -> q1
```

## Desenvolupament

Cal tenir:

- Rust estable i el target de WebAssembly: `rustup target add wasm32-unknown-unknown`.
- `wasm-bindgen-cli`, amb la mateixa versió que la crate `wasm-bindgen` de `Cargo.lock`:
  `cargo install wasm-bindgen-cli --version 0.2.131`.

Per provar-ho i executar-ho en local:

```sh
cargo test                          # tests amb els exemples dels apunts
./build.sh                          # compila a WebAssembly i genera www/pkg
python3 -m http.server 8000 -d www  # obre http://localhost:8000
```

Cada push a `main` executa els tests, compila i publica `www/` a GitHub Pages
(`.github/workflows/pages.yml`).

### Estructura

| Fitxer | Contingut |
|---|---|
| `src/lexer.rs`, `src/parser.rs` | llenguatge de programes |
| `src/expand.rs` | substitució de les crides a subprogrames |
| `src/compile.rs` | numeració de línies i validacions |
| `src/machine.rs` | configuracions i pas de derivació ⊢ |
| `src/nondet.rs` | arbre de fils (indeterminisme) |
| `src/numbers.rs` | codis `<n>` i aplicació computada |
| `src/batch.rs` | mode lot i t(n) |
| `src/automata.rs`, `src/regex.rs` | autòmats finits i expressions regulars |
| `src/wasm.rs` | API per a la pàgina (JSON) |
| `www/index.html` | interfície (HTML, CSS i una mica de JS) |
| `www/examples/` | exemples dels apunts |
| `tests/` | un fitxer de tests per tema |

La semàntica segueix els apunts de l'assignatura. Les decisions preses on els apunts no
diuen res estan documentades a [AGENTS.md](AGENTS.md).

## Autoria i llicència

Desenvolupat per **Miquel A. Cabot** (Universitat de les Illes Balears).

Distribuït sota la [llicència MIT](LICENSE).
