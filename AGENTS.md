# AGENTS.md — Simulador de Teoria de la Computació (Rust + WebAssembly)

Aplicació web estàtica, desplegada a GitHub Pages, per executar pas a pas els
programes i autòmats de l'assignatura **21710 Teoria de la Computació (UIB)**.
Els usuaris són alumnes de 2n d'Enginyeria Informàtica i el professor.

- Referència d'interfície i comportament: `original/multivec-interpreter.html` (JS, un sol fitxer).
- Font de veritat de la semàntica: els apunts a `apunts/*.pdf`. Si l'original JS i els apunts
  no coincideixen, **manen els apunts**. Per llegir-los: `pdftotext -layout fitxer.pdf -`.
- Idioma de la interfície i dels missatges d'error: **català**. Codi i identificadors: anglès.

## Arquitectura

```
Cargo.toml          una sola crate: `turing` (lib, crate-type = ["cdylib", "rlib"])
src/
  lexer.rs          tokens del llenguatge de programes
  parser.rs         AST (diversos `programa ... fi` per fitxer)
  expand.rs         expansió de crides a subprogrames (inlining)
  compile.rs        AST → llista de línies numerades com als apunts
  machine.rs        configuració, pas de derivació (⊢), història per desfer
  nondet.rs         execució indeterminista (arbre de fils)
  automata.rs       AFD/AFN: format de text, simulació, construccions
  regex.rs          expressions regulars ↔ autòmats
  numbers.rs        codis <n> i aplicació computada (tema 2)
  batch.rs          mode lot: execucions massives i t(n) (tema 4)
  wasm.rs           API wasm-bindgen (`Session`); compila també en natiu i es prova amb cargo test
tests/              tests d'integració amb els exemples dels apunts
www/
  index.html        UI (HTML/CSS portat de l'original), JS mínim de pegament
  examples/*.tc     exemples dels apunts, carregables des d'un desplegable
.github/workflows/pages.yml
```

Regles:
- Tota la lògica (parsing, semàntica, autòmats) és Rust i es pot provar amb `cargo test`
  sense wasm. El JS només pinta l'estat i crida l'API; no hi posis semàntica.
- Dependències permeses: `wasm-bindgen`, `serde`, `serde_json`. Res més sense una raó clara
  (res de frameworks UI, res de bundlers, res de npm).
- L'API wasm retorna JSON (`String`) amb l'estat sencer a pintar; la màquina viu a Rust
  (`Session`: `load(src)`, `set_max_steps`, `start(inputs)`, `steps(k)`, `undo`, `reset`, `state`).
  `steps(k)` retorna només les configuracions noves; el JS les afegeix al panell de derivació.
- Disseny minimalista (tema clar/fosc segons el sistema, un sol color d'accent, JetBrains Mono per al codi; panells: codi,
  entrades, cintes, derivació, barra de botons Pas/Executar/Pausa/Desfer/Reiniciar/velocitat).

## Build i desplegament

```
cargo test
./build.sh                         # cargo build --target wasm32 + wasm-bindgen → www/pkg
python3 -m http.server -d www      # prova local
```

`pages.yml`: a cada push a `main`, instal·la Rust estable + target `wasm32-unknown-unknown`
+ `wasm-bindgen-cli` (amb la mateixa versió que la crate `wasm-bindgen` de `Cargo.lock`; si no
coincideixen, falla), executa `cargo test` i `./build.sh`, i publica `www/` amb
`actions/upload-pages-artifact` + `actions/deploy-pages`. Totes les rutes de `www/` han de ser
relatives (el lloc es serveix sota `/<repo>/`). `www/pkg` no es versiona (`.gitignore`).

## El llenguatge de programes (temes 2, 3, 4, 10)

### Lèxic
- Paraules clau: `programa fi dreta esquerra escriure llegir accepta si llavors si_no fsi
  mentre fer fmentre ramificar amb framificar vector simbol tipus_pila empilar desempilar
  empilar_par cim buida`. Els connectors `i o no dins` **no** són reservats (el tema 4 declara
  `i:vector`): es reconeixen només pel context, dins d'una condició.
- `si_no` s'escriu amb guió baix. **No** acceptis `si no` separat: xoca amb `si no buida(pila)`.
- `ent` **no** és paraula clau: és un nom de vector qualsevol.
- Comentaris: `--` fins a final de línia.
- Un enter al principi d'una línia és un número de línia copiat de les transparències: ignora'l.
- Operadors: `=`, `/=`, `(`, `)`, `,`, `:`, `{`, `}`.
- Símbols de l'alfabet Γ: qualsevol caràcter sol que no sigui espai ni puntuació reservada
  (`0 1 2 # $ & * [ ] @ + a b A Z ...`) o un identificador (`p0`, `q_10`, `S`).
  En posició de terme, un identificador que no és un vector/variable declarat és un símbol.

### Sintaxi (gramàtica dels apunts, estesa)
```
Fitxer  → Prog+                          -- el principal és el que tria l'usuari (per defecte, el darrer)
Prog    → programa nom(v1,...,vh) Decl* Bloc fi
Decl    → noms : vector | noms : simbol | pila : tipus_pila
Bloc    → Ins*
Ins     → dreta(v) | esquerra(v) | escriure(v, Term) | escriure(accepta, Term)
        | si Cond llavors Bloc [si_no Bloc] fsi
        | mentre Cond fer Bloc fmentre
        | ramificar Bloc (amb Bloc)* framificar          -- tema 3
        | empilar(pila, Term) | desempilar(pila) | empilar_par(pila, paraula)   -- tema 10
        | nomprog(arg1,...,argh)                         -- crida
Cond    → Term = Term | Term /= Term | buida(pila) | Term dins {s1,...,sn}
        | no Cond | Cond i Cond | Cond o Cond | (Cond)   -- precedència: no > i > o
Term    → símbol | llegir(v) | llegir(accepta) | cim(pila)
```
Les condicions compostes (`i`, `o`, `no`, `dins`) els apunts les introdueixen per als
autòmats amb pila; accepta-les a tot arreu. `i`/`o` s'avaluen **en curtcircuit** d'esquerra a
dreta: `rec_w2wt` (tema 10) fa `mentre no buida(pila) i cim(pila) = llegir(ent)`, que sense
curtcircuit donaria error cada cop que la pila es buida.

### Numeració de línies
Com als apunts: es numera, consecutivament des d'1, cada línia encapçalada per una
instrucció o per `si_no`, `fsi`, `fmentre`, `amb`, `framificar`, `fi`. L'encapçalament i les
declaracions no es numeren. `nF` = posició de `fi`. Els números que surten a les derivacions
són aquests. Mostra al costat de l'editor el **programa expandit** (amb les crides ja
substituïdes) amb la seva numeració, i ressalta la línia actual.

### Configuracions (format exacte de la derivació)
- Un vector: `(n, α, i, r)`. Multivector: `(n, α1, i1, ..., αk, ik, r)` en l'ordre de declaració
  (primer els d'entrada). Amb pila: `(n, α, i, p, r)`. Variables `simbol`: després dels vectors.
- `α` sense els `#` finals; paraula buida = `λ`. Pila de baix a dalt, cim a la dreta (`Zhg`, cim `g`).
- Configuració inicial: `(1, w1, 1, ..., wh, 1, λ, 1, ..., λ, 1, 0)`; pila buida; variables a `#`.
- Cada pas es mostra `C ⊢ C'` i hi ha comptador de passos (tema 4: el temps és el nombre de passos).

### Semàntica de ⊢ (apunts tema 2, 3, 10)
- Casella 0 de cada vector sempre conté `#` i no es pot modificar; `escriure` amb `i = 0` no fa res.
- `escriure(v,t)` amb `i > |α|`: omple amb `#` fins a `i-1` i escriu `t` a la casella `i`.
- `llegir(v)` amb `i = 0` o `i > |α|` val `#`.
- `esquerra(v)` amb `i = 0` → `(nF, α, 0, e)`: error. **L'original JS s'atura on és; els apunts
  salten a `nF` amb `accepta = e`. Fes-ho com els apunts.**
- `si E llavors`: si E és fals salta a la línia següent a `si_no`, o al `fsi` si no n'hi ha.
  `si_no` → salta al seu `fsi`. `fsi` → `n+1`.
- `mentre E fer`: si E és fals salta a `s+1`, on `s` és el seu `fmentre`. `fmentre` → torna al `mentre`.
- `fi`: no hi ha cap C'. Resultat: `r = 1` accepta; `r = e` error (no és aturada legítima); altre → rebutja.
- Pila: `desempilar` o `cim` amb pila buida → `(nF, α, i, p, e)`. `empilar_par(pila, γ1…γn)` empila
  `γn, …, γ1` (γ1 queda al cim); la paraula es parteix per caràcters.
- Variable `x : simbol`: es llegeix/escriu amb `llegir(x)`/`escriure(x,t)`; és un vector d'una casella
  amb punter fix a 1 (`dreta`/`esquerra` sobre ella → error de compilació). Així es pot passar com a
  argument a rutines com `estat_seg(ent, estat)`.
- Si es declara `pila`, valida les restriccions d'autòmat amb pila (només `llegir(ent)` i `dreta(ent)`
  sobre l'entrada, un sol vector d'entrada) i mostra-les com a **avís**, no com a error.
- Límit de passos configurable (per defecte 100 000): si s'arriba, estat «no s'atura (límit)».
  Si una configuració es repeteix exactament en un programa determinista, digues «bucle infinit detectat».

### Crides a subprogrames (tema 2)
`rutina1(v1,...,vh)` **no** és una crida en temps d'execució: és substituir-la, abans d'executar,
pel bloc principal de `rutina1`, canviant els paràmetres `x1..xh` per `v1..vh` (per referència) i
reanomenant els vectors interns de `rutina1` si xoquen amb noms del que crida; aquests interns
passen a ser vectors interns del programa expandit. `accepta` és compartida. Recursió → error.
Si un argument és un terme (`estat_seg(estat, llegir(ent))`, tema 5), crea un vector intern nou
`_argN` i insereix `escriure(_argN, terme)` abans del bloc inlined. (Implementat: `_arg` és una
variable `simbol`, no un vector, perquè no compti com a vector intern d'un autòmat amb pila.)
Si la rutina declara una pila, és la pila (única) del programa que la crida.
Decisió presa: cada crida rep vectors interns nous (`v`, `v_2`, ...), que comencen buits; una
crida dins un bucle s'expandeix un sol cop i, per tant, reutilitza els seus. Les línies inlined
conserven la línia de la rutina al fitxer (el ressaltat salta al codi de la rutina).

### Indeterminisme (tema 3)
`ramificar S1 amb ... amb Sm framificar`: des de C hi ha `m` successors `(nj, α, i, r)`, `nj` = primera
línia de `Sj` (o el `framificar` si `Sj` és buit). `amb` → salta al `framificar`; `framificar` → `n+1`.
- Execució en amplada (BFS) de tots els fils; s'accepta si **algun** fil arriba a `(nF, …, 1)`.
- UI: arbre de derivació (cada node una configuració), clic a un fil per veure'n les cintes;
  límits de fils i de profunditat configurables. El mode pas a pas avança un nivell de l'arbre.
- Implementat (`src/nondet.rs`): una configuració que ja és a l'arbre no s'expandeix de nou.
  Si ja apareix al seu propi camí és un **cicle** (↻, aquell fil no s'atura); si ve d'un altre
  fil és una **fusió** (⇢) i acaba igual que l'original. Sense fils vius ni acceptació: «no
  s'atura» si hi ha algun cicle; si no, «rebutja» (o «error» si tots els fils han fallat).
  El límit de passos de la UI és, en aquest mode, el límit de nodes de l'arbre.
- L'esquema de l'arbre a la UI només mostra l'arrel, els punts de ramificació i les fulles
  (les cadenes d'un sol fill s'hi resumeixen); com a molt 300 files.

### Números (tema 2)
`<n>` = binari de `n` amb el bit menys significatiu primer (`<54> = 011011`, `<0> = λ`).
A cada camp d'entrada, opció «decimal → <n>»; en aturar-se, mostra també el valor decimal del
primer vector (aplicació computada: ha d'acabar a `(nF, <y>, 1, ..., 1)`; avisa si el punter no és aparcat).
- Implementat a `src/numbers.rs` (precisió arbitrària). El botó «dec → <n>» substitueix el contingut
  del camp pel seu codi. En aturar-se, si totes les entrades i el primer vector són paraules sobre
  {0, 1}, es mostra `f(x1, ..., xh) = y`, o per què f no hi està definida (no accepta, o el punter
  del primer vector no és a la casella 1). Els zeros a la dreta no compten (`011011000` = <54>).

## Autòmats finits (temes 5–9)

Segona pestanya, «Autòmats». Format de text:
```
automat A
estats: q0 q1 q2
alfabet: a b
inicials: q0            -- més d'un ⇒ AFN
finals: q2
q0 a -> q0
q0 b -> q1 q2           -- més d'un destí ⇒ AFN; transició absent ⇒ estat pou implícit
```
- Implementat a `src/automata.rs` i `src/regex.rs`. Noms d'estat generats: `{q0,q1}` (subconjunts),
  `(p,q)` (producte), `q0'` (segon autòmat d'una unió/concatenació si els noms xoquen), `pou`,
  `q_λ` (estat nou de L*). Per això les llistes `estats:`/`inicials:`/`finals:` es separen només per
  espais; les comes només separen símbols. Els resultats de les construccions s'afegeixen al text
  com a autòmats nous (`det_A`, `unio_A_B`, ...).
- Simulació pas a pas: AFD amb configuracions `(q, w) ⊢ (p, w')`; AFN amb el conjunt d'estats actius
  a cada pas (i l'arbre de càlculs, opcional). Els AFN dels apunts **no** tenen transicions λ.
- Diagrama: SVG generat a Rust (estats en cercle, inicial amb fletxa, finals amb doble cercle).
- Construccions (tema 6–7): determinització (subconjunts, només estats accessibles), complementari
  (completa primer), unió, intersecció (producte), concatenació, estrella de Kleene, transposició.
  El resultat apareix com a nou autòmat editable.
- Expressions regulars (tema 8): sintaxi `λ ∅ a + · *` (també `ε` per λ, `.` per ·, i
  concatenació implícita; **no** `0` per ∅, que és un símbol de l'alfabet binari). La UI té botons
  per inserir λ ∅ ·. Expressió → AFN amb la construcció dels apunts; AFN → expressió amb el
  sistema d'equacions dels significats per l'esquerra i el lema d'Arden (X = XA + B ⇒ BA*),
  eliminant els estats de l'últim al primer.
- Pont amb els programes: «Exporta com a programa» genera `rec_finits_estats` + `estat_seg` com al
  tema 5 i l'obre a la pestanya de programes.

## Complexitat (tema 4)

Mode «lot»: executa el programa sobre una llista d'entrades o sobre totes les paraules de Σ*
fins a longitud `n`. Taula (entrada, |w|, passos, resultat) i gràfic SVG del màxim de passos per
longitud (t(n) del pitjor cas).
- Implementat a `src/batch.rs` (botó «Mode lot» al peu). Segueix la definició del tema 4: el temps
  d'una entrada és la derivació més llarga entre **tots** els fils (s'explora per nivells, sense
  aturar-se quan un fil accepta); si algun fil no s'atura abans del límit, el temps és ∞ (—).
  En un programa determinista és el nombre de passos ⊢. El límit de passos del peu és, aquí, el
  de configuracions per entrada. Amb diversos vectors d'entrada, Σ* genera les tuples amb
  longitud total ≤ n i |w| és la suma. Com a molt 10 000 entrades per lot. Clicar una fila
  carrega aquella entrada al mode pas a pas.

## Exemples i tests

Transcriu des dels PDF (cada un a `www/examples/` i com a test a `tests/`):
- Tema 2: `zeroperun`, `perdos`, `doblar`, `copiar`. Tema 3: `generar_paraula`.
- Tema 4: `successor`. Tema 5: `rec_finits_estats` + `estat_seg`.
- Tema 10: `rec_anbn`, `rec_w2wt`, `recExpressio`, `rec_L` + `estat_seg`.
- Tests clau:
  - `zeroperun` amb `101`: la derivació ha de coincidir **exactament** amb la de la transparència
    (`(1,101,1,0) ⊢ (2,101,1,0) ⊢ … ⊢ (24,111,1,1)`), excepte una línia que la transparència
    repeteix per error (vegeu `tests/tema2.rs`).
  - `zeroperun` amb `111`: no s'atura (arriba al límit).
  - `successor`: 7n + 9 passes segons el tema 4, comptant la instrucció `fi`; és a dir 7n + 8 passos ⊢
    (n = nombre d'1 inicials). El comptador de la UI mostra passos ⊢.
  - `rec_anbn`: accepta `λ`, `ab`, `aabb`; rebutja `aab`, `ba`.
  - Indeterminisme: unió amb `ramificar` accepta si qualsevol branca accepta.
  - Error: `esquerra(ent)` a la casella 0 → configuració `(nF, α, 0, e)`.
  - Autòmats: AFN → AFD accepta el mateix que l'AFN sobre totes les paraules fins a longitud 6.

## Ordre de feina

1. Lexer, parser, compile, machine per a programes d'un i diversos vectors + tests del tema 2.
2. `wasm.rs` + `www/index.html` portant la UI de l'original; desplegament a Pages funcionant.
3. Crides a subprogrames i fitxers amb diversos programes; programa expandit a la UI.
4. Pila, variables `simbol`, condicions compostes (tema 10).
5. Indeterminisme amb arbre de fils (tema 3).
6. Autòmats finits, construccions i expressions regulars (temes 5–8).
7. Mode lot / complexitat (tema 4).

Cada fase acaba amb `cargo test` en verd i la pàgina provada al navegador.

## Fora d'abast (de moment)

Gramàtiques incontextuals i arbres de derivació (tema 1), verificació amb assercions
(temes 9 i 11) i codificació `<P>` de programes (tema 2). Les assercions dels apunts es poden
escriure com a comentaris `--`.
