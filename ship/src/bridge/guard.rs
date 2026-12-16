//! La Guardia: ultimo controllo prima dell'invio.
//!
//! Ogni azione rifiutata dall'Admiralty è un round perso,
//! con quello che la nave sa. È una funzione pura: legge
//! la Memoria, non la cambia e non scrive log.

use common::geometry::{Map, visible};
use common::messages::messages::info_types::{Action, Letter, MAX_CHARACTERS, MAX_CLUES, MAX_LETTERS};
use common::shared::ShipId;

use crate::memoria::Memoria;
use crate::memoria::carta::direzione;

/// Perché la Guardia ha scartato un'azione.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scarto {
    /// Siamo affondati: solo `Hold`.
    Affondata,
    /// `Move` verso una cella non vicina.
    NonVicina,
    /// `Move` fuori dalla mappa.
    FuoriMappa,
    /// `Move` verso terra.
    Terra,
    /// `Move` su uno scoglio con gli scogli vietati.
    Scoglio,
    /// `Move` controvento.
    ControVento,
    /// `Move` su una cella occupata da una nave visibile.
    Occupata,
    /// `Moor` da già ormeggiati.
    GiaOrmeggiata,
    /// `Moor` su un'isola che non è accanto a noi.
    IsolaNonAccanto,
    /// `AskClue` senza essere ormeggiati.
    NonOrmeggiata,
    /// `Bombard` su noi stessi, una nave affondata o sconosciuta.
    BersaglioNonValido,
    /// `Bombard` fuori tiro.
    FuoriTiro,
    /// `Bombard` su una nave non visibile.
    NonVisibile,
    /// `Declare` su una cella che non è in T.
    NonCandidata,
    /// Alleanze: la nave non le usa.
    Diplomazia,
    /// Una variante di `Action` che non conosciamo.
    Sconosciuta,
}

/// Controlla un'azione con le regole e con quello che sappiamo.
///
/// I controlli si fanno nell'ordine della tabella della specifica e si
/// restituisce il primo che fallisce: l'ordine fa parte del contratto. `Hold` passa
/// sempre, anche da affondati. Non va mai in panic.
///
/// # Errors
///
/// Restituisce il motivo dello scarto se l'azione non va inviata.
pub fn controlla<T: Map>(mem: &Memoria<T>, azione: Action) -> Result<(), Scarto> {
    if azione == Action::Hold {
        return Ok(());
    }
    if mem.stato.affondata {
        return Err(Scarto::Affondata);
    }
    match azione {
        Action::Move { to } => controlla_move(mem, to),
        Action::Moor { island } => {
            if mem.stato.ormeggiata {
                return Err(Scarto::GiaOrmeggiata);
            }
            // Senza la cella attuale nella Carta la Memoria è incoerente.
            let qui = mem.qui().ok_or(Scarto::Affondata)?;
            if mem.carta.isole_accanto(qui).contains(&island) {
                Ok(())
            } else {
                Err(Scarto::IsolaNonAccanto)
            }
        }
        Action::AskClue => {
            if mem.stato.ormeggiata {
                Ok(())
            } else {
                Err(Scarto::NonOrmeggiata)
            }
        }
        Action::Bombard { target } => controlla_bombard(mem, target),
        Action::Declare => {
            let qui = mem.qui().ok_or(Scarto::Affondata)?;
            if mem.credenza.contiene(qui) {
                Ok(())
            } else {
                Err(Scarto::NonCandidata)
            }
        }
        Action::ProposeAlliance { .. } | Action::AcceptAlliance { .. } | Action::BreakAlliance => {
            Err(Scarto::Diplomazia)
        }
        Action::Hold => Ok(()),
        // `Action` è `#[non_exhaustive]`: una variante nuova non si invia.
        _ => Err(Scarto::Sconosciuta),
    }
}

/// I controlli di `Move{to}`, nell'ordine della specifica.
fn controlla_move<T: Map>(mem: &Memoria<T>, to: common::geometry::Cell) -> Result<(), Scarto> {
    let carta = &mem.carta;
    let stato = &mem.stato;
    if !carta.mappa().contains(to) {
        return Err(Scarto::FuoriMappa);
    }
    // La Carta indicizza solo l'acqua: niente indice vuol dire terra.
    let i = carta.indice(to).ok_or(Scarto::Terra)?;
    let d = direzione(stato.posizione, to).ok_or(Scarto::NonVicina)?;
    // Lo scoglio si può attraversare solo se la taratura lo permette e lo scafo
    // resta sopra zero: il danno è sempre `rock_damage()` (main §2.2).
    let scafo_basso = stato.scafo <= carta.params().rock_damage();
    if carta.e_scoglio(i) && (mem.taratura.scogli_vietati || scafo_basso) {
        return Err(Scarto::Scoglio);
    }
    if !carta.aperta(stato.round, d) {
        return Err(Scarto::ControVento);
    }
    if stato.visibili.iter().any(|&(_, c)| c == to) {
        return Err(Scarto::Occupata);
    }
    Ok(())
}

/// I controlli di `Bombard{target}`, nell'ordine della specifica.
fn controlla_bombard<T: Map>(mem: &Memoria<T>, target: ShipId) -> Result<(), Scarto> {
    let carta = &mem.carta;
    let stato = &mem.stato;
    if target == carta.io() || !carta.roster().contains(&target) || stato.affondate.contains(&target) {
        return Err(Scarto::BersaglioNonValido);
    }
    let Some(&(_, cella)) = stato.visibili.iter().find(|(id, _)| *id == target) else {
        return Err(Scarto::NonVisibile);
    };
    let params = carta.params();
    if stato.posizione.distance(cella) > params.bombard_range {
        return Err(Scarto::FuoriTiro);
    }
    if !visible(carta.mappa(), stato.posizione, cella, params.vision_range) {
        return Err(Scarto::NonVisibile);
    }
    Ok(())
}

/// Taglia la posta ai limiti del protocollo e scarta i destinatari non validi.
///
/// 1. Toglie le lettere per noi stessi, per una nave fuori dal roster o già affondata.
/// 2. Tiene al massimo [`MAX_LETTERS`] lettere, nell'ordine ricevuto.
/// 3. In ogni lettera tiene al massimo [`MAX_CLUES`] indizi.
/// 4. Taglia il testo a [`MAX_CHARACTERS`] **byte** senza spezzare un carattere. Il
///    Common Code conta i caratteri, e i byte sono sempre almeno quanti i caratteri:
///    così il limite è rispettato in ogni caso.
///
/// Superare un limite fa perdere tutta la submission, azione :
/// per questo si taglia prima. Non va mai in panic.
#[must_use]
pub fn controlla_posta<T: Map>(mem: &Memoria<T>, posta: Vec<Letter>) -> Vec<Letter> {
    let carta = &mem.carta;
    posta
        .into_iter()
        .filter(|l| l.to != carta.io() && carta.roster().contains(&l.to) && !mem.stato.affondate.contains(&l.to))
        .take(MAX_LETTERS)
        .map(|mut l| {
            l.clues.truncate(MAX_CLUES);
            taglia_testo(&mut l.text, MAX_CHARACTERS);
            l
        })
        .collect()
}

/// Taglia `testo` ad al massimo `max` byte, arretrando fino a un confine di carattere.
fn taglia_testo(testo: &mut String, max: usize) {
    if testo.len() <= max {
        return;
    }
    let mut n = max;
    while !testo.is_char_boundary(n) {
        n -= 1; // n > 0: l'indice 0 è sempre un confine
    }
    testo.truncate(n);
}

#[cfg(test)]
mod tests {
    //! Test di C1, con una Memoria costruita a mano su una mappa di raggio 4.
    //!
    //! I test segnati `#[ignore = "serve la Carta (A0)"]` hanno bisogno della Carta
    //! vera: con lo stub la Carta non conosce l'acqua e ogni `Move` sembra `Terra`.
    //! Quando A0 è in `main`, si tolgono gli `ignore`.

    use common::clues::Clue;
    use common::geometry::{Cell, DefaultMap, Direction, Terrain};
    use common::messages::messages::info_types::{Action, Letter};
    use common::shared::{IslandId, Params, ShipId};
    use proptest::prelude::*;

    use super::{Scarto, controlla, controlla_posta};
    use crate::memoria::carta::DIREZIONI;
    use crate::memoria::{Benvenuto, Memoria};
    use crate::taratura::Taratura;

    const ISOLA: Cell = Cell { q: 0, r: 0 };
    const SCOGLIO: Cell = Cell { q: 2, r: 0 };

    /// Raggio 4: un'isola al centro, uno scoglio in (2, 0), il resto acqua libera.
    fn memoria() -> Memoria<DefaultMap> {
        let celle = ISOLA.disc(4).map(|c| {
            let t = if c == ISOLA {
                Terrain::Island(IslandId(0))
            } else if c == SCOGLIO {
                Terrain::Rock
            } else {
                Terrain::Clear
            };
            (c, t)
        });
        let mappa = DefaultMap::try_new(4, celle).expect("mappa valida");
        let benvenuto = Benvenuto {
            io: ShipId(0),
            roster: ShipId::ALL.to_vec(),
            params: Params::default().with_archipelago_radius(4).with_island_count(1),
            mappa,
            seme_vento: 7,
        };
        Memoria::nuova(benvenuto, Taratura::default())
    }

    /// Un round in cui la direzione `d` è aperta (`aperta = true`) o chiusa.
    fn round_con(mem: &Memoria<DefaultMap>, d: Direction, aperta: bool) -> u32 {
        (1..=600)
            .find(|&r| mem.carta.aperta(r, d) == aperta)
            .expect("in 600 round il vento cambia")
    }

    /// Mette la nave in `da` al round in cui la mossa verso `a` è aperta.
    fn pronta_a_muovere(mem: &mut Memoria<DefaultMap>, da: Cell, a: Cell) {
        let d = DIREZIONI.into_iter().find(|d| da.neighbour(*d) == a).expect("vicine");
        mem.stato.posizione = da;
        mem.stato.round = round_con(mem, d, true);
    }

    fn lettera(to: u8, indizi: usize, testo: &str) -> Letter {
        Letter {
            to: ShipId(to),
            clues: vec![
                Clue::Within {
                    centre: ISOLA,
                    radius: 1
                };
                indizi
            ],
            text: testo.to_owned(),
        }
    }

    // --- Hold e affondata --------------------------------------------------

    #[test]
    fn hold_passa_anche_da_affondati() {
        let mut mem = memoria();
        assert_eq!(controlla(&mem, Action::Hold), Ok(()));
        mem.stato.affondata = true;
        assert_eq!(controlla(&mem, Action::Hold), Ok(()));
    }

    #[test]
    fn da_affondati_si_scarta_tutto_tranne_hold() {
        let mut mem = memoria();
        mem.stato.affondata = true;
        mem.stato.ormeggiata = true;
        for azione in [
            Action::Move {
                to: Cell { q: 3, r: 0 },
            },
            Action::Moor { island: IslandId(0) },
            Action::AskClue,
            Action::Bombard { target: ShipId(1) },
            Action::Declare,
            Action::BreakAlliance,
        ] {
            assert_eq!(controlla(&mem, azione), Err(Scarto::Affondata), "{azione:?}");
        }
    }

    // --- Move --------------------------------------------------------------

    #[test]
    fn move_fuori_mappa() {
        let mem = memoria(); // partenza (4, 0), sul bordo
        assert_eq!(
            controlla(
                &mem,
                Action::Move {
                    to: Cell { q: 5, r: 0 }
                }
            ),
            Err(Scarto::FuoriMappa)
        );
    }

    #[test]
    fn move_verso_terra() {
        let mut mem = memoria();
        mem.stato.posizione = Cell { q: 1, r: 0 };
        assert_eq!(controlla(&mem, Action::Move { to: ISOLA }), Err(Scarto::Terra));
    }

    #[test]
    #[ignore = "serve la Carta (A0)"]
    fn move_legale_passa() {
        let mut mem = memoria();
        let (da, a) = (Cell { q: 4, r: 0 }, Cell { q: 3, r: 0 });
        pronta_a_muovere(&mut mem, da, a);
        assert_eq!(controlla(&mem, Action::Move { to: a }), Ok(()));
    }

    #[test]
    #[ignore = "serve la Carta (A0)"]
    fn move_non_vicina() {
        let mem = memoria(); // partenza (4, 0)
        assert_eq!(
            controlla(
                &mem,
                Action::Move {
                    to: Cell { q: 2, r: 1 }
                }
            ),
            Err(Scarto::NonVicina)
        );
    }

    #[test]
    #[ignore = "serve la Carta (A0)"]
    fn move_su_scoglio() {
        let mut mem = memoria();
        let da = Cell { q: 3, r: 0 };
        pronta_a_muovere(&mut mem, da, SCOGLIO);
        // Scogli vietati (la taratura di oggi): mai.
        assert_eq!(controlla(&mem, Action::Move { to: SCOGLIO }), Err(Scarto::Scoglio));
        // Scogli permessi: solo se lo scafo resta sopra zero (3 > danno 2).
        mem.taratura.scogli_vietati = false;
        assert_eq!(controlla(&mem, Action::Move { to: SCOGLIO }), Ok(()));
        mem.stato.scafo = 2;
        assert_eq!(controlla(&mem, Action::Move { to: SCOGLIO }), Err(Scarto::Scoglio));
    }

    #[test]
    #[ignore = "serve la Carta (A0)"]
    fn move_controvento() {
        let mut mem = memoria();
        let (da, a) = (Cell { q: 4, r: 0 }, Cell { q: 3, r: 0 });
        mem.stato.posizione = da;
        mem.stato.round = round_con(&mem, Direction::West, false);
        assert_eq!(controlla(&mem, Action::Move { to: a }), Err(Scarto::ControVento));
        mem.stato.round = round_con(&mem, Direction::West, true);
        assert_eq!(controlla(&mem, Action::Move { to: a }), Ok(()));
    }

    #[test]
    #[ignore = "serve la Carta (A0)"]
    fn ordine_scoglio_prima_del_controvento() {
        // Un Move che è insieme controvento e su uno scoglio dà Scoglio.
        let mut mem = memoria();
        mem.stato.posizione = Cell { q: 3, r: 0 };
        mem.stato.round = round_con(&mem, Direction::West, false);
        assert_eq!(controlla(&mem, Action::Move { to: SCOGLIO }), Err(Scarto::Scoglio));
    }

    #[test]
    #[ignore = "serve la Carta (A0)"]
    fn move_su_cella_occupata() {
        let mut mem = memoria();
        let (da, a) = (Cell { q: 4, r: 0 }, Cell { q: 3, r: 0 });
        pronta_a_muovere(&mut mem, da, a);
        mem.stato.visibili = vec![(ShipId(2), a)];
        assert_eq!(controlla(&mem, Action::Move { to: a }), Err(Scarto::Occupata));
        mem.stato.visibili = vec![(ShipId(2), Cell { q: 4, r: -1 })];
        assert_eq!(controlla(&mem, Action::Move { to: a }), Ok(()));
    }

    // --- Moor e AskClue ----------------------------------------------------

    #[test]
    fn moor_da_gia_ormeggiati() {
        let mut mem = memoria();
        mem.stato.posizione = Cell { q: 1, r: 0 };
        mem.stato.ormeggiata = true;
        assert_eq!(
            controlla(&mem, Action::Moor { island: IslandId(0) }),
            Err(Scarto::GiaOrmeggiata)
        );
    }

    #[test]
    #[ignore = "serve la Carta (A0)"]
    fn moor_solo_accanto_all_isola() {
        let mut mem = memoria();
        mem.stato.posizione = Cell { q: 3, r: 0 };
        assert_eq!(
            controlla(&mem, Action::Moor { island: IslandId(0) }),
            Err(Scarto::IsolaNonAccanto)
        );
        mem.stato.posizione = Cell { q: 1, r: 0 };
        assert_eq!(controlla(&mem, Action::Moor { island: IslandId(0) }), Ok(()));
        assert_eq!(
            controlla(&mem, Action::Moor { island: IslandId(7) }),
            Err(Scarto::IsolaNonAccanto)
        );
    }

    #[test]
    fn askclue_solo_da_ormeggiati() {
        let mut mem = memoria();
        assert_eq!(controlla(&mem, Action::AskClue), Err(Scarto::NonOrmeggiata));
        mem.stato.ormeggiata = true;
        assert_eq!(controlla(&mem, Action::AskClue), Ok(()));
    }

    // --- Bombard -----------------------------------------------------------

    #[test]
    fn bombard_bersaglio_non_valido() {
        let mut mem = memoria();
        mem.stato.affondate.insert(ShipId(3));
        for target in [ShipId(0), ShipId(9), ShipId(3)] {
            assert_eq!(
                controlla(&mem, Action::Bombard { target }),
                Err(Scarto::BersaglioNonValido),
                "{target:?}"
            );
        }
    }

    #[test]
    fn bombard_non_visibile_fuori_tiro_e_buono() {
        let mut mem = memoria();
        mem.stato.posizione = Cell { q: 3, r: 0 };
        let bombard = Action::Bombard { target: ShipId(1) };
        assert_eq!(controlla(&mem, bombard), Err(Scarto::NonVisibile));
        mem.stato.visibili = vec![(ShipId(1), Cell { q: -1, r: 0 })]; // distanza 4 > 2
        assert_eq!(controlla(&mem, bombard), Err(Scarto::FuoriTiro));
        mem.stato.visibili = vec![(ShipId(1), Cell { q: 3, r: -2 })]; // distanza 2
        assert_eq!(controlla(&mem, bombard), Ok(()));
    }

    #[test]
    fn bombard_dietro_l_isola() {
        // Da (1, 0) a (-1, 0): distanza 2, ma l'isola in (0, 0) sta in mezzo.
        let mut mem = memoria();
        mem.stato.posizione = Cell { q: 1, r: 0 };
        mem.stato.visibili = vec![(ShipId(1), Cell { q: -1, r: 0 })];
        assert_eq!(
            controlla(&mem, Action::Bombard { target: ShipId(1) }),
            Err(Scarto::NonVisibile)
        );
    }

    // --- Declare, alleanze -------------------------------------------------

    #[test]
    #[ignore = "serve la Carta (A0)"]
    fn declare_solo_su_una_candidata() {
        let mut mem = memoria();
        // L'angolo di partenza non è mai ammissibile (main §2.3 p. 7).
        assert_eq!(controlla(&mem, Action::Declare), Err(Scarto::NonCandidata));
        let candidata = mem
            .credenza
            .candidati()
            .first()
            .and_then(|&i| mem.carta.cella(i))
            .expect("T non è vuoto");
        mem.stato.posizione = candidata;
        assert_eq!(controlla(&mem, Action::Declare), Ok(()));
    }

    #[test]
    fn alleanze_scartate() {
        let mem = memoria();
        for azione in [
            Action::ProposeAlliance { to: ShipId(1) },
            Action::AcceptAlliance { proposer: ShipId(1) },
            Action::BreakAlliance,
        ] {
            assert_eq!(controlla(&mem, azione), Err(Scarto::Diplomazia), "{azione:?}");
        }
    }

    // --- Posta -------------------------------------------------------------

    #[test]
    fn posta_tagliata_ai_limiti() {
        let mem = memoria();
        // 300 caratteri con lettere accentate: 2 byte ciascuna, 600 byte.
        let testo: String = "è".repeat(300);
        let posta: Vec<Letter> = (1..=5).map(|to| lettera(to, 6, &testo)).collect();
        let tagliata = controlla_posta(&mem, posta);
        assert_eq!(tagliata.len(), 3);
        assert_eq!(
            tagliata.iter().map(|l| l.to).collect::<Vec<_>>(),
            vec![ShipId(1), ShipId(2), ShipId(3)],
            "nell'ordine ricevuto"
        );
        for l in &tagliata {
            assert_eq!(l.clues.len(), 4);
            assert!(l.text.len() <= 256);
            assert_eq!(l.text.chars().count(), 128, "nessun carattere spezzato");
        }
    }

    #[test]
    fn posta_senza_destinatari_non_validi() {
        let mut mem = memoria();
        mem.stato.affondate.insert(ShipId(2));
        let posta = vec![
            lettera(0, 1, "a noi"),
            lettera(9, 1, "fuori"),
            lettera(2, 1, "affondata"),
            lettera(4, 1, "ok"),
        ];
        let tagliata = controlla_posta(&mem, posta);
        assert_eq!(tagliata.len(), 1);
        assert_eq!(tagliata.first().map(|l| l.to), Some(ShipId(4)));
    }

    #[test]
    fn posta_corta_non_cambia() {
        let mem = memoria();
        let posta = vec![lettera(1, 2, "ciao")];
        assert_eq!(controlla_posta(&mem, posta.clone()), posta);
    }

    // --- A tappeto ---------------------------------------------------------

    fn una_azione() -> impl Strategy<Value = Action> {
        let cella = (-10_i32..=10, -10_i32..=10).prop_map(|(q, r)| Cell { q, r });
        prop_oneof![
            cella.prop_map(|to| Action::Move { to }),
            any::<u8>().prop_map(|i| Action::Moor { island: IslandId(i) }),
            Just(Action::AskClue),
            any::<u8>().prop_map(|s| Action::Bombard { target: ShipId(s) }),
            any::<u8>().prop_map(|s| Action::ProposeAlliance { to: ShipId(s) }),
            any::<u8>().prop_map(|s| Action::AcceptAlliance { proposer: ShipId(s) }),
            Just(Action::BreakAlliance),
            Just(Action::Declare),
            Just(Action::Hold),
        ]
    }

    proptest! {
        /// Per qualunque azione e qualunque stato, `controlla` non va mai in panic.
        #[test]
        fn controlla_non_va_mai_in_panic(
            azione in una_azione(),
            q in -10_i32..=10,
            r in -10_i32..=10,
            round in any::<u32>(),
            scafo in 0_u32..5,
            ormeggiata in any::<bool>(),
            affondata in any::<bool>(),
        ) {
            let mut mem = memoria();
            mem.stato.posizione = Cell { q, r };
            mem.stato.round = round;
            mem.stato.scafo = scafo;
            mem.stato.ormeggiata = ormeggiata;
            mem.stato.affondata = affondata;
            mem.stato.visibili = vec![(ShipId(1), Cell { q: 1, r: 1 })];
            let _ = controlla(&mem, azione);
        }

        /// Per qualunque posta, `controlla_posta` rispetta i limiti e non va in panic.
        #[test]
        fn posta_sempre_nei_limiti(
            lettere in prop::collection::vec((any::<u8>(), 0_usize..8, ".{0,400}"), 0..8),
        ) {
            let mem = memoria();
            let posta: Vec<Letter> = lettere.iter().map(|(to, n, t)| lettera(*to, *n, t)).collect();
            let tagliata = controlla_posta(&mem, posta);
            prop_assert!(tagliata.len() <= 3);
            for l in &tagliata {
                prop_assert!(l.clues.len() <= 4);
                prop_assert!(l.text.len() <= 256);
                prop_assert!(l.to != ShipId(0) && l.to.0 < 6);
            }
        }
    }
}
