Genera i casi di test per la mia isola Isla de Muerta, nel crate
`islands/lucarchive-isla-de-muerta` (struct `IslaDeMuerta`). Leggi il nome del package da
`islands/lucarchive-isla-de-muerta/Cargo.toml` e usalo in tutti i comandi `-p <package>`.
Al momento il crate non ha nessun test.

## Regole di AGENTS.md (da seguire alla lettera)
1. Crea `.agents/plans/plan-2026-12-23-<NNN>/`: guarda le cartelle già presenti in
   `.agents/plans/` e usa il primo numero libero per la data di oggi (001 se non ce ne sono).
2. Salva questo prompt parola per parola in `initial-prompt.md`.
3. Prima di scrivere codice, scrivi `plan.md` con il piano: elenco dei test, cosa controlla
   ciascuno, dove li metti. Fermati e mostrami il piano prima di implementare.
4. Alla fine scrivi `result.md` con le modifiche fatte, le verifiche eseguite (comandi e
   risultato) e tutte le domande e risposte di questa conversazione.
   Scrivi `plan.md` e `result.md` in inglese, come i piani già presenti nella repo.
5. MAI modificare codice scritto da un altro utente git. Controlla con `git log` / `git blame`:
   puoi toccare solo file scritti da lucarchive. In pratica tocca solo:
   - `islands/lucarchive-isla-de-muerta/tests/` (nuova cartella)
   - `islands/lucarchive-isla-de-muerta/Cargo.toml` (solo per aggiungere le dev-dependencies)
   - `Cargo.lock` (si aggiorna da solo)
   - la cartella del piano
   Non modificare `src/lib.rs`: se un test scopre un bug, non correggerlo. Scrivilo in
   `result.md` e chiedimi cosa fare.
6. Commit atomici e conventional (es. `test(isla-de-muerta): ...`, `docs(plans): ...`), sul
   branch corrente `fix/lucarchive-islands`. Non fare push.
7. Prima di ogni commit `cargo fmt --all --check` deve passare. Se non passa e l'ultimo commit
   non è di lucarchive, fai un unico commit `style: format code`.
8. Ogni item pubblico ha un doc comment che dice cosa garantisce; niente panic non documentati.

## Cosa testare
Testa il comportamento attraverso il trait `Island` del Common Code
(rev `275f3b6`, `src/islandtrait/src/island.rs`): leggi il contratto lì e controlla l'isola
contro il contratto, non solo contro il codice attuale. Scrivi test black-box in
`islands/lucarchive-isla-de-muerta/tests/isla_de_muerta.rs`, usando solo l'API pubblica
(`IslaDeMuerta::new`, i metodi del trait, `round_advance` con numeri di round espliciti
a partire da 2).

Comportamento atteso (dai commenti di `lib.rs`):
- 6 berth: tutte le 6 Ship (`ShipId::ALL`) possono ormeggiare insieme; una Ship già
  ormeggiata riceve `Refused`; `moor` ignora le chiamate che `can_moor` rifiuterebbe;
  chi ha già il clue completo può ormeggiare di nuovo.
- Riparazione: `repair_hull` dà `Accepted(1)` a ogni chiamata per ogni Ship ormeggiata
  (il Chart la chiama a ogni round), `Refused` per chi non è ormeggiato.
- Clue: `Wait(4)` → `Wait(1)` → dopo 4 round il clue indebolito; poi `Wait(8)` e dopo
  8 round il clue originale; poi `NothingMore`, `has_more_to_offer == false`,
  `remaining_wait == None`. Chi non è ormeggiato riceve `Refused`.
- Indebolimento dal seed: per un `Within` di raggio 3 il primo clue ha raggio 5, 6 o 7.
  Stesso seed → stesso primo clue. Su abbastanza seed compaiono tutti e tre i valori.
  Il primo clue è uguale per tutte le Ship della stessa isola.
- Un `Nearer` che uscirebbe dalla mappa viene indebolito di meno; se non si può indebolire
  (es. a=(0,0), b=(8,0) su raggio 12) la prima risposta è già l'originale.
- Lasciare l'isola durante un'attesa la azzera (contratto di `leave_berth`); i round passati
  fuori non contano; il clue indebolito già ricevuto resta, quindi al ritorno si aspettano 8 round.
- Ogni Ship che aspetta quanto richiesto ottiene prima o poi il clue originale.
- I metodi di sola lettura (`can_moor`, `is_moored`, `remaining_wait`, `has_more_to_offer`)
  non cambiano nulla: chiamarli non modifica le risposte successive.
- `ask_history`: `Refused` se non ormeggiato; altrimenti i round di ormeggio dei rivali,
  in ordine crescente, senza chi chiede tra le chiavi.
- Determinismo: due isole con stesso init e stessa sequenza di chiamate danno risposte uguali.

Con proptest (aggiungi `[dev-dependencies] proptest.workspace = true` al Cargo.toml del crate):
- per ogni seed e ogni Clue valido sulla mappa (Within, Beyond, HalfPlane, Nearer), il primo
  clue ha la stessa variante dell'originale e `holds` su ogni cella della mappa dove vale
  l'originale. Per stare nella mappa usa `Cell::distance` del Common Code: non scrivere
  aritmetica esagonale a mano (main.pdf sez. 2.1);
- il determinismo su sequenze casuali di azioni.

## Stile
Test semplici e leggibili: un comportamento per test, nomi in inglese che lo descrivono
(es. `the_full_clue_costs_eight_more_rounds`), helper piccoli (`island_with`,
`pass_rounds`), costanti `SHIP_A`, `SHIP_B`..., commenti brevi solo dove servono.

## Verifica
- `cargo test -p <package>`
- `cargo clippy -p <package> --all-targets -- -W clippy::pedantic -D warnings`
- `cargo fmt --all --check`
- `cargo check --workspace --all-targets` (deve compilare anche dopo il rinomino delle cartelle)
Il clippy di tutto il workspace richiede clippy >= 0.1.97 per un lint di `admiralty`:
se la tua versione è più vecchia, segnalalo in `result.md` invece di toccare `admiralty`.
