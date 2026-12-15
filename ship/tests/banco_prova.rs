//! Il banco di prova si prova da solo (C3, Majheaale): i mari, le regole e il ciclo
//! della partita, prima di usarlo per provare la nave.

mod banco;

use banco::{MareDiProva, NOI, Partita, Pratica, ammissibile};
use common::geometry::{Cell, DefaultMap, Direction, Map};
use common::islandtrait::island::IslandResponse;
use common::messages::api::ship::{CommsOutcome, ShipChannelManager, ShipMessageManager};
use common::messages::messages::info_types::Action;
use common::messages::messages::message_types::{AdmiraltyToShip, ShipToAdmiralty};
use common::shiptrait::ship_trait::ShipTrait;
use common::views::{Event, Rejection};
use common::wind::wind_at;

const DIREZIONI: [Direction; 6] = [
    Direction::East,
    Direction::NorthEast,
    Direction::NorthWest,
    Direction::West,
    Direction::SouthWest,
    Direction::SouthEast,
];

/// Una nave finta che risponde `Hold` a ogni round e si ferma al `GameOver`.
struct SempreHold {
    canali: ShipChannelManager<DefaultMap>,
}

impl ShipTrait<DefaultMap> for SempreHold {
    fn new(channels: ShipChannelManager<DefaultMap>) -> Self {
        Self { canali: channels }
    }

    fn run(&mut self) {
        loop {
            match self.canali.receive_from_admiralty() {
                CommsOutcome::Success(Some(AdmiraltyToShip::RoundOpen { round, token, .. })) => {
                    let _ = self.canali.send_to_admiralty(ShipToAdmiralty::Submit {
                        round,
                        token,
                        action: Action::Hold,
                        outbox: Vec::new(),
                    });
                }
                CommsOutcome::Success(Some(AdmiraltyToShip::GameOver { .. })) | CommsOutcome::NonExistent => {
                    return;
                }
                _ => {}
            }
        }
    }
}

// --- I mari -----------------------------------------------------------------

/// Test di C3: ogni mare semplice ha davvero una sola cella possibile, il tesoro.
#[test]
fn semplice_ha_una_sola_soluzione() {
    for seme in 1..=100 {
        let mare = MareDiProva::semplice(seme);
        assert_eq!(mare.soluzioni(), vec![mare.tesoro], "seme {seme}");
        assert!(ammissibile(&mare.mappa, mare.tesoro), "seme {seme}");
        assert_eq!(mare.isole.len(), 6, "seme {seme}");
        for isola in &mare.isole {
            assert!(isola.indizio.holds(mare.tesoro), "indizio falso, seme {seme}");
        }
    }
}

#[test]
fn semplice_e_deterministico() {
    let a = MareDiProva::semplice(42);
    let b = MareDiProva::semplice(42);
    assert_eq!(a.tesoro, b.tesoro);
    assert_eq!(a.seme_vento, b.seme_vento);
    assert_eq!(a.isole, b.isole);
    assert_eq!(a.mappa, b.mappa);
}

#[test]
fn semplice_rispetta_i_parametri() {
    let mare = MareDiProva::semplice(7);
    assert_eq!(mare.params.archipelago_radius, 8);
    assert_eq!(mare.params.island_count, 6);
    let scogli = mare
        .mappa
        .water_cells()
        .filter(|&c| mare.mappa.terrain(c) == Some(common::geometry::Terrain::Rock))
        .count();
    assert_eq!(scogli, 4);
    // Attese 0, 2, 5 a turno; una isola su sei rifiuta; niente indizi deboli né chiusure.
    let attese: Vec<u32> = mare.isole.iter().map(|i| i.attesa).collect();
    assert_eq!(attese, vec![0, 2, 5, 0, 2, 5]);
    assert_eq!(mare.isole.iter().filter(|i| i.rifiuta).count(), 1);
    assert!(mare.isole.iter().all(|i| i.debole.is_none() && i.chiusa_ogni.is_none()));
}

// --- Le regole --------------------------------------------------------------

/// Test di C3: un `Move` controvento viene rifiutato con `AgainstTheWind`.
#[test]
fn move_controvento_rifiutato() {
    let mare = MareDiProva::semplice(3);
    let mut partita = Partita::nuova(mare);
    let partenza = partita.posizione;
    // Cerca un round in cui la rotta chiusa porta in acqua.
    let (round, to) = (1..=60)
        .find_map(|round| {
            let vento = wind_at(partita.mare.seme_vento, round);
            let chiusa = DIREZIONI.into_iter().find(|d| d.relative_angle(vento) == 3)?;
            let to = partenza.neighbour(chiusa);
            partita.mare.mappa.is_water(to).then_some((round, to))
        })
        .expect("in 60 round il vento chiude una rotta verso l'acqua");
    let effetto = partita.applica(round, Action::Move { to });
    assert_eq!(effetto.rifiuto, Some(Rejection::AgainstTheWind));
    assert_eq!(partita.posizione, partenza, "una mossa rifiutata non sposta la nave");
}

#[test]
fn move_legale_sposta_la_nave() {
    let mut partita = Partita::nuova(MareDiProva::semplice(3));
    let partenza = partita.posizione;
    let vento = wind_at(partita.mare.seme_vento, 1);
    let to = DIREZIONI
        .into_iter()
        .filter(|d| d.relative_angle(vento) != 3)
        .map(|d| partenza.neighbour(d))
        .find(|&c| partita.mare.mappa.terrain(c) == Some(common::geometry::Terrain::Clear))
        .expect("dall'angolo c'è sempre una vicina libera e aperta");
    let effetto = partita.applica(1, Action::Move { to });
    assert_eq!(effetto.rifiuto, None);
    assert_eq!(partita.posizione, to);
}

#[test]
fn move_non_vicino_e_fuori_mappa() {
    let mut partita = Partita::nuova(MareDiProva::semplice(3));
    let lontana = Cell { q: 0, r: 0 };
    assert_eq!(
        partita.applica(1, Action::Move { to: lontana }).rifiuto,
        Some(Rejection::NotANeighbour)
    );
    // Dall'angolo est (8, 0), la vicina a est (9, 0) è fuori dal mare.
    assert_eq!(
        partita
            .applica(
                1,
                Action::Move {
                    to: Cell { q: 9, r: 0 }
                }
            )
            .rifiuto,
        Some(Rejection::OutsideArchipelago)
    );
}

/// Porta la nave su un attracco dell'isola `k` e la ormeggia.
fn ormeggia(partita: &mut Partita, k: usize) {
    let isola = partita.mare.isole[k].clone();
    partita.posizione = isola.celle[0].neighbour(Direction::East);
    let effetto = partita.applica(1, Action::Moor { island: isola.id });
    assert_eq!(effetto.eventi, vec![Event::Moored { island: isola.id }]);
}

#[test]
fn askclue_senza_ormeggio_rifiutata() {
    let mut partita = Partita::nuova(MareDiProva::semplice(5));
    assert_eq!(partita.applica(1, Action::AskClue).rifiuto, Some(Rejection::NotMoored));
}

#[test]
fn isola_fa_aspettare_poi_risponde_poi_basta() {
    let mut partita = Partita::nuova(MareDiProva::semplice(5));
    // L'isola 1 ha attesa 2.
    ormeggia(&mut partita, 1);
    let id = partita.mare.isole[1].id;
    let indizio = partita.mare.isole[1].indizio;
    let risposta = |e: banco::Effetto| match e.eventi.as_slice() {
        [Event::Answered { answer, .. }] => answer.clone(),
        altro => panic!("attesa una risposta, arrivato {altro:?}"),
    };
    assert_eq!(risposta(partita.applica(10, Action::AskClue)), IslandResponse::Wait(2));
    assert_eq!(risposta(partita.applica(11, Action::AskClue)), IslandResponse::Wait(1));
    assert_eq!(
        risposta(partita.applica(12, Action::AskClue)),
        IslandResponse::Respond(indizio)
    );
    assert_eq!(
        risposta(partita.applica(13, Action::AskClue)),
        IslandResponse::NothingMore
    );
    assert!(partita.indizi.contains(&indizio));
    assert_eq!(partita.ormeggio, Some(id));
}

#[test]
fn salpare_azzera_sempre_l_attesa() {
    // Protocol §8.2: per ogni isola, salpare durante l'attesa fa ripartire da capo.
    let mare = MareDiProva::semplice(5);
    for k in [1_usize, 2] {
        let mut partita = Partita::nuova(mare.clone());
        ormeggia(&mut partita, k);
        partita.applica(10, Action::AskClue);
        assert!(matches!(partita.pratiche[k], Pratica::InAttesa { .. }));
        // Salpa con una mossa legale qualunque.
        let qui = partita.posizione;
        let (round, to) = (11..=80)
            .find_map(|round| {
                let vento = wind_at(partita.mare.seme_vento, round);
                DIREZIONI
                    .into_iter()
                    .filter(|d| d.relative_angle(vento) != 3)
                    .map(|d| qui.neighbour(d))
                    .find(|&c| partita.mare.mappa.terrain(c) == Some(common::geometry::Terrain::Clear))
                    .map(|c| (round, c))
            })
            .expect("una mossa legale esiste");
        assert_eq!(partita.applica(round, Action::Move { to }).rifiuto, None);
        assert_eq!(partita.ormeggio, None, "un Move toglie l'ormeggio");
        assert_eq!(partita.pratiche[k], Pratica::Nuova, "isola {k}");
    }
}

#[test]
fn isola_che_rifiuta() {
    let mut partita = Partita::nuova(MareDiProva::semplice(5));
    ormeggia(&mut partita, 5);
    let effetto = partita.applica(1, Action::AskClue);
    assert!(matches!(
        effetto.eventi.as_slice(),
        [Event::Answered {
            answer: IslandResponse::Refused,
            ..
        }]
    ));
}

#[test]
fn declare_giusta_e_sbagliata() {
    let mut partita = Partita::nuova(MareDiProva::semplice(9));
    let sbagliata = partita.posizione;
    assert_eq!(
        partita.applica(1, Action::Declare).eventi,
        vec![Event::Declared {
            ship: NOI,
            cell: sbagliata
        }]
    );
    partita.posizione = partita.mare.tesoro;
    assert!(partita.applica(2, Action::Declare).vittoria);
}

#[test]
fn alleanze_non_previste() {
    let mut partita = Partita::nuova(MareDiProva::semplice(9));
    let effetto = partita.applica(1, Action::BreakAlliance);
    assert_eq!(effetto.rifiuto, Some(Rejection::RoundError));
}

// --- Il ciclo della partita -------------------------------------------------

/// Test di C3: una nave che fa sempre `Hold` arriva a `round_max` senza panic.
#[test]
fn nave_sempre_hold_arriva_a_round_max() {
    let esito = MareDiProva::semplice(1).gioca_con::<SempreHold>(20);
    assert!(!esito.vinto);
    assert_eq!(esito.round, 20);
    assert_eq!(esito.azioni, vec![Action::Hold; 20]);
    assert!(esito.rifiuti.is_empty());
    assert_eq!(esito.ritardi, 0);
}

#[test]
fn la_nostra_nave_gioca_sul_banco_senza_panic() {
    let mut mare = MareDiProva::semplice(2);
    mare.posta_bugiarda = true;
    let esito = mare.gioca(30);
    assert_eq!(esito.round, 30);
    assert_eq!(esito.azioni.len(), 30);
    assert_eq!(esito.ritardi, 0);
}

// --- Scogli, navi ferme e vista ---------------------------------------------

/// Una mossa legale (vicina, con il vento giusto) verso `to`, se esiste un round
/// tra `da` e `da + 60` in cui il vento la permette.
fn round_aperto(partita: &Partita, da: u32, to: Cell) -> Option<u32> {
    let d = DIREZIONI.into_iter().find(|d| partita.posizione.neighbour(*d) == to)?;
    (da..da + 60).find(|&r| d.relative_angle(wind_at(partita.mare.seme_vento, r)) != 3)
}

#[test]
fn due_scogli_affondano_la_nave() {
    let mut partita = Partita::nuova(MareDiProva::semplice(4));
    // Scafo 3, danno 2: il primo scoglio lascia 1, il secondo affonda.
    let scoglio = partita
        .mare
        .mappa
        .water_cells()
        .find(|&c| partita.mare.mappa.terrain(c) == Some(common::geometry::Terrain::Rock))
        .expect("ci sono quattro scogli");
    let accanto = DIREZIONI
        .into_iter()
        .map(|d| scoglio.neighbour(d))
        .find(|&c| partita.mare.mappa.terrain(c) == Some(common::geometry::Terrain::Clear))
        .expect("uno scoglio ha una vicina libera");

    partita.posizione = accanto;
    let r = round_aperto(&partita, 1, scoglio).expect("il vento gira");
    let effetto = partita.applica(r, Action::Move { to: scoglio });
    assert_eq!(effetto.eventi, vec![Event::StruckRock { ship: NOI }]);
    assert_eq!(partita.scafo, 1);

    let r = round_aperto(&partita, r + 1, accanto).expect("il vento gira");
    assert_eq!(partita.applica(r, Action::Move { to: accanto }).rifiuto, None);
    let r = round_aperto(&partita, r + 1, scoglio).expect("il vento gira");
    let effetto = partita.applica(r, Action::Move { to: scoglio });
    assert_eq!(
        effetto.eventi,
        vec![Event::StruckRock { ship: NOI }, Event::Sunk { ship: NOI, by: None }]
    );
    assert!(partita.affondata);
    // Da affondati nessuna azione ha effetto.
    assert_eq!(partita.applica(r + 1, Action::Declare), banco::Effetto::default());
}

#[test]
fn cella_occupata_e_vista() {
    let mut mare = MareDiProva::semplice(6);
    let partenza = Partita::nuova(mare.clone()).posizione;
    // Una nave ferma accanto a noi e una lontanissima, fuori vista.
    let vento = wind_at(mare.seme_vento, 1);
    let vicina = DIREZIONI
        .into_iter()
        .filter(|d| d.relative_angle(vento) != 3)
        .map(|d| partenza.neighbour(d))
        .find(|&c| mare.mappa.terrain(c) == Some(common::geometry::Terrain::Clear))
        .expect("una vicina libera e aperta");
    let lontana = Cell { q: -8, r: 0 }; // l'angolo opposto: distanza 16 > vision_range
    mare.altre_navi = vec![
        (common::shared::ShipId(1), vicina),
        (common::shared::ShipId(2), lontana),
    ];
    let mut partita = Partita::nuova(mare);

    let vista = partita.vista();
    assert_eq!(*vista.ship_position.get(NOI), Some(partenza));
    assert_eq!(*vista.ship_position.get(common::shared::ShipId(1)), Some(vicina));
    assert_eq!(*vista.ship_position.get(common::shared::ShipId(2)), None);

    assert_eq!(
        partita.applica(1, Action::Move { to: vicina }).rifiuto,
        Some(Rejection::CellOccupied)
    );
}

// --- Novità della v1.3 ------------------------------------------------------

#[test]
fn genera_ha_una_sola_soluzione() {
    for (seme, raggio) in [(1, 12), (2, 12), (3, 20), (4, 40)] {
        let mare = MareDiProva::genera(seme, raggio);
        assert_eq!(mare.params.archipelago_radius, raggio);
        assert_eq!(mare.soluzioni(), vec![mare.tesoro], "seme {seme}, raggio {raggio}");
    }
}

#[test]
fn isola_debole_poi_piena() {
    // Isola 1: attesa 2; indizio debole di 2 passi, quello pieno dopo altri 3 round.
    let mut partita = Partita::nuova(MareDiProva::semplice(5).con_isole_deboli(2, 3));
    ormeggia(&mut partita, 1);
    let isola = partita.mare.isole[1].clone();
    let debole = isola.debole.expect("indebolita");
    assert_ne!(debole, isola.indizio);
    assert!(debole.holds(partita.mare.tesoro), "anche l'indizio debole è vero");
    let risposta = |e: banco::Effetto| match e.eventi.as_slice() {
        [Event::Answered { answer, .. }] => answer.clone(),
        altro => panic!("attesa una risposta, arrivato {altro:?}"),
    };
    assert_eq!(risposta(partita.applica(10, Action::AskClue)), IslandResponse::Wait(2));
    assert_eq!(
        risposta(partita.applica(12, Action::AskClue)),
        IslandResponse::Respond(debole)
    );
    assert_eq!(risposta(partita.applica(13, Action::AskClue)), IslandResponse::Wait(2));
    assert_eq!(
        risposta(partita.applica(15, Action::AskClue)),
        IslandResponse::Respond(isola.indizio)
    );
    assert_eq!(
        risposta(partita.applica(16, Action::AskClue)),
        IslandResponse::NothingMore
    );
}

#[test]
fn isola_con_attesa_zero_da_subito_il_debole() {
    // Isola 0: attesa 0.
    let mut partita = Partita::nuova(MareDiProva::semplice(5).con_isole_deboli(1, 0));
    ormeggia(&mut partita, 0);
    let isola = partita.mare.isole[0].clone();
    let eventi = |e: banco::Effetto| e.eventi;
    assert_eq!(
        eventi(partita.applica(3, Action::AskClue)),
        vec![Event::Answered {
            island: isola.id,
            answer: IslandResponse::Respond(isola.debole.expect("indebolita"))
        }]
    );
    // attesa_piena = 0: la domanda dopo dà subito quello pieno.
    assert_eq!(
        eventi(partita.applica(4, Action::AskClue)),
        vec![Event::Answered {
            island: isola.id,
            answer: IslandResponse::Respond(isola.indizio)
        }]
    );
}

#[test]
fn salpare_dopo_il_debole_riparte_da_capo() {
    let mut partita = Partita::nuova(MareDiProva::semplice(5).con_isole_deboli(2, 5));
    ormeggia(&mut partita, 0);
    partita.applica(3, Action::AskClue); // indizio debole
    assert!(matches!(partita.pratiche[0], Pratica::Debole { .. }));
    let qui = partita.posizione;
    let to = DIREZIONI
        .into_iter()
        .map(|d| qui.neighbour(d))
        .find(|&c| partita.mare.mappa.terrain(c) == Some(common::geometry::Terrain::Clear))
        .expect("una vicina libera");
    let r = round_aperto(&partita, 4, to).expect("il vento gira");
    assert_eq!(partita.applica(r, Action::Move { to }).rifiuto, None);
    assert_eq!(partita.pratiche[0], Pratica::Nuova);
}

#[test]
fn ormeggio_rifiutato_nei_round_di_chiusura() {
    let mut partita = Partita::nuova(MareDiProva::semplice(5).con_ormeggi_chiusi(4));
    let isola = partita.mare.isole[1].clone();
    partita.posizione = isola.celle[0].neighbour(Direction::East);
    let moor = Action::Moor { island: isola.id };
    assert_eq!(partita.applica(8, moor).rifiuto, Some(Rejection::IslandRefused));
    assert_eq!(partita.ormeggio, None);
    assert_eq!(
        partita.applica(9, moor).eventi,
        vec![Event::Moored { island: isola.id }]
    );
}

#[test]
fn colpi_fino_ad_affondare_una_nave_ferma() {
    let mut mare = MareDiProva::semplice(6);
    let partenza = Partita::nuova(mare.clone()).posizione;
    // Una nave ferma a distanza 2 dal nostro angolo (8, 0), a tiro (bombard_range = 2).
    // Le isole stanno ad almeno 3 celle dagli angoli, quindi qui c'è acqua.
    let bersaglio = common::shared::ShipId(3);
    let cella = partenza.neighbour(Direction::West).neighbour(Direction::NorthWest);
    assert!(mare.mappa.is_water(cella));
    mare.altre_navi = vec![(bersaglio, cella)];
    let mut partita = Partita::nuova(mare);

    // Scafo 3, danno 1: tre colpi.
    for (round, resta) in [(1, 2), (2, 1)] {
        let effetto = partita.applica(round, Action::Bombard { target: bersaglio });
        assert_eq!(
            effetto.eventi,
            vec![
                Event::Fired {
                    by: NOI,
                    target: bersaglio
                },
                Event::Hit {
                    target: bersaglio,
                    hull_left: resta
                }
            ]
        );
    }
    let effetto = partita.applica(3, Action::Bombard { target: bersaglio });
    assert_eq!(
        effetto.eventi.last(),
        Some(&Event::Sunk {
            ship: bersaglio,
            by: Some(NOI)
        })
    );
    // Affondata: sparisce dalla vista e non si può più colpire.
    assert_eq!(*partita.vista().ship_position.get(bersaglio), None);
    assert_eq!(
        partita.applica(4, Action::Bombard { target: bersaglio }).rifiuto,
        Some(Rejection::NotVisible)
    );
}

#[test]
fn colpo_fuori_tiro_o_a_nessuno() {
    let mut mare = MareDiProva::semplice(6);
    let lontana = Cell { q: 4, r: 0 }; // dall'angolo (8, 0): distanza 4 > bombard_range
    mare.altre_navi = vec![(common::shared::ShipId(1), lontana)];
    let mut partita = Partita::nuova(mare);
    if partita.mare.mappa.is_water(lontana) {
        assert_eq!(
            partita
                .applica(
                    1,
                    Action::Bombard {
                        target: common::shared::ShipId(1)
                    }
                )
                .rifiuto,
            Some(Rejection::OutOfRange)
        );
    }
    assert_eq!(
        partita
            .applica(
                1,
                Action::Bombard {
                    target: common::shared::ShipId(4)
                }
            )
            .rifiuto,
        Some(Rejection::NotVisible)
    );
}

#[test]
fn una_nave_affondata_libera_la_cella() {
    let mut mare = MareDiProva::semplice(6);
    let partenza = Partita::nuova(mare.clone()).posizione;
    let vento = wind_at(mare.seme_vento, 10);
    let vicina = DIREZIONI
        .into_iter()
        .filter(|d| d.relative_angle(vento) != 3)
        .map(|d| partenza.neighbour(d))
        .find(|&c| mare.mappa.terrain(c) == Some(common::geometry::Terrain::Clear))
        .expect("una vicina libera e aperta al round 10");
    let bersaglio = common::shared::ShipId(2);
    mare.altre_navi = vec![(bersaglio, vicina)];
    let mut partita = Partita::nuova(mare);
    assert_eq!(
        partita.applica(1, Action::Move { to: vicina }).rifiuto,
        Some(Rejection::CellOccupied)
    );
    for round in 1..=3 {
        partita.applica(round, Action::Bombard { target: bersaglio });
    }
    assert_eq!(partita.applica(10, Action::Move { to: vicina }).rifiuto, None);
}
