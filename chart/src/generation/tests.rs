//! Unit tests for the private helpers of `generation`

use super::*;

// helper function: a sea of clear water with the given radius
fn empty_sea(radius: u32) -> BTreeMap<Cell, Terrain> {
    let mut sea = BTreeMap::new();
    let origin = Cell { q: 0, r: 0 };
    for cell in origin.disc(radius) {
        sea.insert(cell, Terrain::Clear);
    }

    sea
}

// helper function: places the islands on the given sea (the sea is changed in place)
fn place_on_empty_sea(
    seed: Seed,
    params: &Params,
    sea: &mut BTreeMap<Cell, Terrain>,
) -> Result<Vec<(IslandId, BTreeSet<Cell>)>, GenError> {
    let forbidden = forbidden_cells(sea, params.archipelago_radius);
    let mut generator = ChaCha12Rng::seed_from_u64(seed);
    place_islands(&mut generator, params, sea, &forbidden)
}

// helper function: places the islands and then the cliffs on the given sea
fn place_islands_and_cliffs(seed: Seed, params: &Params, sea: &mut BTreeMap<Cell, Terrain>) -> Result<(), GenError> {
    let forbidden = forbidden_cells(sea, params.archipelago_radius);
    let mut generator = ChaCha12Rng::seed_from_u64(seed);
    place_islands(&mut generator, params, sea, &forbidden)?;
    place_cliffs(&mut generator, params, sea, &forbidden)
}

// helper function: places the islands, the cliffs and then the rocks on the given sea
fn place_islands_cliffs_and_rocks(
    seed: Seed,
    params: &Params,
    sea: &mut BTreeMap<Cell, Terrain>,
) -> Result<(), GenError> {
    let forbidden = forbidden_cells(sea, params.archipelago_radius);
    let mut generator = ChaCha12Rng::seed_from_u64(seed);
    place_islands(&mut generator, params, sea, &forbidden)?;
    place_cliffs(&mut generator, params, sea, &forbidden)?;
    place_rocks(&mut generator, params, sea, &forbidden)
}

// helper function: places islands, cliffs and rocks, then treasure
fn place_everything_and_treasure(
    seed: Seed,
    params: &Params,
    sea: &mut BTreeMap<Cell, Terrain>,
) -> Result<Cell, GenError> {
    let forbidden = forbidden_cells(sea, params.archipelago_radius);
    let mut generator = ChaCha12Rng::seed_from_u64(seed);
    place_islands(&mut generator, params, sea, &forbidden)?;
    place_cliffs(&mut generator, params, sea, &forbidden)?;
    place_rocks(&mut generator, params, sea, &forbidden)?;
    place_treasure(&mut generator, sea, &forbidden)
}
mod seeds {
    use super::*;

    #[test]
    fn generate_seeds_is_deterministic() {
        assert_eq!(generate_seeds(42), generate_seeds(42));
    }
}

mod vision {
    use super::*;

    #[test]
    fn radius_smaller_than_vision_range_is_refused() {
        let params = Params::default().with_archipelago_radius(1).with_vision_range(2);
        assert_eq!(generate(42, &params).unwrap_err(), GenError::VisionRangeTooHigh);
    }

    #[test]
    fn radius_equal_to_vision_range_is_refused() {
        let params = Params::default().with_archipelago_radius(1).with_vision_range(1);
        assert_eq!(generate(42, &params).unwrap_err(), GenError::VisionRangeTooHigh);
    }
}

mod islands {
    use super::*;

    //forbitten cells checks:
    #[test]
    fn radius_2_has_18_forbidden_cells() {
        let sea = empty_sea(2);
        assert_eq!(forbidden_cells(&sea, 2).len(), 18);
    }

    #[test]
    fn radius_3_has_24_forbidden_cells() {
        let sea = empty_sea(3);
        assert_eq!(forbidden_cells(&sea, 3).len(), 24);
    }

    #[test]
    fn radius_2_leaves_only_the_origin_free() {
        let sea = empty_sea(2);
        let forbidden = forbidden_cells(&sea, 2);
        for &cell in sea.keys() {
            if cell == (Cell { q: 0, r: 0 }) {
                assert!(!forbidden.contains(&cell));
            } else {
                assert!(forbidden.contains(&cell));
            }
        }
    }

    #[test]
    fn forbidden_cell_is_not_free() {
        let sea = empty_sea(3);
        let forbidden = forbidden_cells(&sea, 3);
        let corner = Cell { q: 3, r: 0 };
        assert!(!is_free(&sea, &forbidden, corner));
    }

    #[test]
    fn cell_next_to_an_island_is_not_free() {
        let mut sea = empty_sea(3);
        let forbidden = BTreeSet::new();
        sea.insert(Cell { q: 0, r: 0 }, Terrain::Island(IslandId(0)));
        assert!(!is_free(&sea, &forbidden, Cell { q: 1, r: 0 }));
        assert!(is_free(&sea, &forbidden, Cell { q: 2, r: 0 }));
    }

    #[test]
    fn island_can_grow_next_to_itself_but_not_next_to_another() {
        let mut sea = empty_sea(3);
        let forbidden = BTreeSet::new();
        sea.insert(Cell { q: 0, r: 0 }, Terrain::Island(IslandId(0)));
        let next_to_it = Cell { q: 1, r: 0 };
        assert!(can_grow_into(&sea, &forbidden, next_to_it, IslandId(0)));
        assert!(!can_grow_into(&sea, &forbidden, next_to_it, IslandId(1)));
    }

    #[test]
    fn empty_sea_water_is_connected() {
        assert!(water_connected(&empty_sea(3)));
    }

    #[test]
    fn a_wall_of_land_splits_the_water() {
        let mut sea = empty_sea(3);
        // a line of land across the whole map, from one edge to the other
        for r in -3..=3 {
            sea.insert(Cell { q: 0, r }, Terrain::Cliff);
        }
        assert!(!water_connected(&sea));
    }

    #[test]
    fn cell_in_open_water_cannot_split_the_water() {
        let sea = empty_sea(3);
        assert!(!could_split_water(&sea, Cell { q: 0, r: 0 }));
    }

    #[test]
    fn cell_between_two_lands_could_split_the_water() {
        let mut sea = empty_sea(3);
        let cell = Cell { q: 0, r: 0 };
        // land on two opposite sides: East and West
        sea.insert(Cell { q: 1, r: 0 }, Terrain::Cliff);
        sea.insert(Cell { q: -1, r: 0 }, Terrain::Cliff);
        assert!(could_split_water(&sea, cell));
    }

    #[test]
    fn a_wall_of_rocks_splits_the_water() {
        let mut sea = empty_sea(3);
        // rocks are water, but ships cannot sail through them
        for r in -3..=3 {
            sea.insert(Cell { q: 0, r }, Terrain::Rock);
        }
        assert!(!water_connected(&sea));
    }

    #[test]
    fn cell_between_two_rocks_could_split_the_water() {
        let mut sea = empty_sea(3);
        let cell = Cell { q: 0, r: 0 };
        // rocks on two opposite sides: East and West
        sea.insert(Cell { q: 1, r: 0 }, Terrain::Rock);
        sea.insert(Cell { q: -1, r: 0 }, Terrain::Rock);
        assert!(could_split_water(&sea, cell));
    }

    #[test]
    fn radius_1_cant_place_one_island() {
        let params = Params::default().with_archipelago_radius(1).with_island_count(1);
        let mut sea = empty_sea(1);
        let result = place_on_empty_sea(0, &params, &mut sea);
        assert_eq!(
            result,
            Err(GenError::CantPlace {
                item: GenErrItem::Island
            })
        );
    }

    #[test]
    fn radius_2_one_island_goes_on_the_origin() {
        let params = Params::default().with_archipelago_radius(2).with_island_count(1);
        let mut sea = empty_sea(2);
        let islands = place_on_empty_sea(0, &params, &mut sea).unwrap();
        let origin = Cell { q: 0, r: 0 };

        assert_eq!(islands.len(), 1);
        assert!(islands[0].1.contains(&origin));
        assert_eq!(sea.get(&origin), Some(&Terrain::Island(IslandId(0))));
    }

    #[test]
    fn radius_2_cant_place_two_islands() {
        let params = Params::default().with_archipelago_radius(2).with_island_count(2);
        let mut sea = empty_sea(2);
        let result = place_on_empty_sea(0, &params, &mut sea);
        assert_eq!(
            result,
            Err(GenError::CantPlace {
                item: GenErrItem::Island
            })
        );
    }

    #[test]
    fn zero_islands_is_fine() {
        let params = Params::default().with_island_count(0);
        let mut sea = empty_sea(params.archipelago_radius);
        let result = place_on_empty_sea(0, &params, &mut sea);
        assert_eq!(result, Ok(Vec::new()));
    }

    // place_islands: the rules, with default params over a few seeds
    #[test]
    fn islands_follow_the_rules() {
        let params = Params::default();
        for seed in 0..10 {
            let mut sea = empty_sea(params.archipelago_radius);
            let forbidden = forbidden_cells(&sea, params.archipelago_radius);
            let islands = place_on_empty_sea(seed, &params, &mut sea).unwrap();

            assert_eq!(islands.len(), usize::from(params.island_count));
            for (i, (id, _)) in islands.iter().enumerate() {
                assert_eq!(usize::from(id.0), i);
            }

            for (id, footprint) in &islands {
                for cell in footprint {
                    // on the map as this island, and never forbidden
                    assert_eq!(sea.get(cell), Some(&Terrain::Island(*id)));
                    assert!(!forbidden.contains(cell));

                    // never touching another island
                    for n in cell.neighbours() {
                        if let Some(Terrain::Island(other)) = sea.get(&n) {
                            assert_eq!(other, id);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn every_footprint_is_connected() {
        let params = Params::default();
        for seed in 0..10 {
            let mut sea = empty_sea(params.archipelago_radius);
            let islands = place_on_empty_sea(seed, &params, &mut sea).unwrap();
            for (_, footprint) in islands {
                let first = *footprint.iter().next().unwrap();
                let mut seen = BTreeSet::new();
                seen.insert(first);
                let mut to_visit = vec![first];
                while let Some(cell) = to_visit.pop() {
                    for n in cell.neighbours() {
                        if footprint.contains(&n) && !seen.contains(&n) {
                            seen.insert(n);
                            to_visit.push(n);
                        }
                    }
                }
                assert_eq!(seen.len(), footprint.len());
            }
        }
    }

    #[test]
    fn water_stays_connected_and_room_is_left() {
        let params = Params::default();
        let reserved = usize::from(params.cliff_count) + usize::from(params.rock_count);
        for seed in 0..10 {
            let mut sea = empty_sea(params.archipelago_radius);
            let forbidden = forbidden_cells(&sea, params.archipelago_radius);
            place_on_empty_sea(seed, &params, &mut sea).unwrap();
            assert!(water_connected(&sea));
            assert!(room_for_cliffs(&sea, &forbidden) >= reserved);
        }
    }

    #[test]
    fn place_islands_is_deterministic() {
        let params = Params::default();
        let mut sea_a = empty_sea(params.archipelago_radius);
        let mut sea_b = empty_sea(params.archipelago_radius);
        let result_a = place_on_empty_sea(7, &params, &mut sea_a);
        let result_b = place_on_empty_sea(7, &params, &mut sea_b);
        assert_eq!(result_a, result_b);
        assert_eq!(sea_a, sea_b);
    }
}

mod cliffs {
    use super::*;

    #[test]
    fn radius_1_cant_place_one_cliff() {
        let params = Params::default()
            .with_archipelago_radius(1)
            .with_island_count(0)
            .with_cliff_count(1);
        let mut sea = empty_sea(1);
        let result = place_islands_and_cliffs(0, &params, &mut sea);
        assert_eq!(
            result,
            Err(GenError::CantPlace {
                item: GenErrItem::Cliff
            })
        );
    }

    #[test]
    fn radius_2_one_cliff_goes_on_the_origin() {
        let params = Params::default()
            .with_archipelago_radius(2)
            .with_island_count(0)
            .with_cliff_count(1);
        let mut sea = empty_sea(2);
        let result = place_islands_and_cliffs(0, &params, &mut sea);
        assert_eq!(result, Ok(()));
        assert_eq!(sea.get(&Cell { q: 0, r: 0 }), Some(&Terrain::Cliff));
    }

    #[test]
    fn radius_2_cant_place_two_cliffs() {
        let params = Params::default()
            .with_archipelago_radius(2)
            .with_island_count(0)
            .with_cliff_count(2);
        let mut sea = empty_sea(2);
        let result = place_islands_and_cliffs(0, &params, &mut sea);
        assert_eq!(
            result,
            Err(GenError::CantPlace {
                item: GenErrItem::Cliff
            })
        );
    }

    #[test]
    fn radius_2_cant_place_a_cliff_after_an_island() {
        let params = Params::default()
            .with_archipelago_radius(2)
            .with_island_count(1)
            .with_cliff_count(1);
        let mut sea = empty_sea(2);
        let result = place_islands_and_cliffs(0, &params, &mut sea);
        assert_eq!(
            result,
            Err(GenError::CantPlace {
                item: GenErrItem::Cliff
            })
        );
    }

    #[test]
    fn zero_cliffs_is_fine() {
        let params = Params::default().with_island_count(0).with_cliff_count(0);
        let mut sea = empty_sea(params.archipelago_radius);
        let result = place_islands_and_cliffs(0, &params, &mut sea);
        assert_eq!(result, Ok(()));
    }

    #[test]
    fn cliffs_follow_the_rules() {
        let params = Params::default();
        // generates some test worlds
        for seed in 0..10 {
            let mut sea = empty_sea(params.archipelago_radius);
            let forbidden = forbidden_cells(&sea, params.archipelago_radius);
            place_islands_and_cliffs(seed, &params, &mut sea).unwrap();

            let mut cliffs = 0;
            for (cell, terrain) in &sea {
                if *terrain == Terrain::Cliff {
                    cliffs += 1;

                    // cheks that a cliffs isnt a forbitten one
                    assert!(!forbidden.contains(cell));

                    // cheks that a cliff is not next to an island
                    for n in cell.neighbours() {
                        assert!(!matches!(sea.get(&n), Some(Terrain::Island(_))));
                    }
                }
            }

            //checks the number of cliffs
            assert_eq!(cliffs, usize::from(params.cliff_count));
            //checks that the water is connected
            assert!(water_connected(&sea));
        }
    }

    #[test]
    fn place_cliffs_is_deterministic() {
        let params = Params::default();
        let mut sea_a = empty_sea(params.archipelago_radius);
        let mut sea_b = empty_sea(params.archipelago_radius);
        let result_a = place_islands_and_cliffs(7, &params, &mut sea_a);
        let result_b = place_islands_and_cliffs(7, &params, &mut sea_b);
        assert_eq!(result_a, result_b);
        assert_eq!(sea_a, sea_b);
    }
}

mod rocks {
    use super::*;

    #[test]
    fn radius_2_one_rock_goes_on_the_origin() {
        let params = Params::default()
            .with_archipelago_radius(2)
            .with_island_count(0)
            .with_cliff_count(0)
            .with_rock_count(1);
        let mut sea = empty_sea(2);
        let result = place_islands_cliffs_and_rocks(0, &params, &mut sea);
        assert_eq!(result, Ok(()));
        assert_eq!(sea.get(&Cell { q: 0, r: 0 }), Some(&Terrain::Rock));
    }

    #[test]
    fn radius_2_cant_place_a_rock_after_a_cliff() {
        let params = Params::default()
            .with_archipelago_radius(2)
            .with_island_count(0)
            .with_cliff_count(1)
            .with_rock_count(1);
        let mut sea = empty_sea(2);
        let result = place_islands_cliffs_and_rocks(0, &params, &mut sea);
        assert_eq!(result, Err(GenError::CantPlace { item: GenErrItem::Rock }));
    }

    #[test]
    fn zero_rocks_is_fine() {
        let params = Params::default()
            .with_island_count(0)
            .with_cliff_count(0)
            .with_rock_count(0);
        let mut sea = empty_sea(params.archipelago_radius);
        let result = place_islands_cliffs_and_rocks(0, &params, &mut sea);
        assert_eq!(result, Ok(()));
    }

    #[test]
    fn rocks_follow_the_rules() {
        let params = Params::default();
        // generates some test worlds
        for seed in 0..10 {
            let mut sea = empty_sea(params.archipelago_radius);
            let forbidden = forbidden_cells(&sea, params.archipelago_radius);
            place_islands_cliffs_and_rocks(seed, &params, &mut sea).unwrap();

            let mut rocks = 0;
            for (cell, terrain) in &sea {
                if *terrain == Terrain::Rock {
                    rocks += 1;
                    // checks that a rock isnt on a forbidden cell
                    assert!(!forbidden.contains(cell));
                }
            }

            // checks the number of rocks
            assert_eq!(rocks, usize::from(params.rock_count));
            // checks that the clear water is still connected
            assert!(water_connected(&sea));
        }
    }

    #[test]
    fn place_rocks_is_deterministic() {
        let params = Params::default();
        let mut sea_a = empty_sea(params.archipelago_radius);
        let mut sea_b = empty_sea(params.archipelago_radius);
        let result_a = place_islands_cliffs_and_rocks(7, &params, &mut sea_a);
        let result_b = place_islands_cliffs_and_rocks(7, &params, &mut sea_b);
        assert_eq!(result_a, result_b);
        assert_eq!(sea_a, sea_b);
    }
}

mod water {
    use super::*;

    #[test]
    fn generate_never_splits_the_clear_water() {
        let params = Params::default();
        for seed in 0..10 {
            let result = generate(seed, &params);
            assert!(!matches!(result, Err(GenError::WaterNotConnected)));
        }
    }
}

mod treasure {
    use super::*;

    #[test]
    fn radius_2_treasure_goes_on_the_origin() {
        let params = Params::default()
            .with_archipelago_radius(2)
            .with_island_count(0)
            .with_cliff_count(0)
            .with_rock_count(0);
        let mut sea = empty_sea(2);
        let result = place_everything_and_treasure(0, &params, &mut sea);
        assert_eq!(result, Ok(Cell { q: 0, r: 0 }));
    }

    #[test]
    fn radius_2_cant_place_the_treasure_after_a_cliff() {
        let params = Params::default()
            .with_archipelago_radius(2)
            .with_island_count(0)
            .with_cliff_count(1)
            .with_rock_count(0);
        let mut sea = empty_sea(2);
        let result = place_everything_and_treasure(0, &params, &mut sea);
        assert_eq!(
            result,
            Err(GenError::CantPlace {
                item: GenErrItem::Treasure
            })
        );
    }

    #[test]
    fn cell_next_to_a_cliff_is_found() {
        let mut sea = empty_sea(3);
        sea.insert(Cell { q: 1, r: 0 }, Terrain::Cliff);
        // the origin touches the cliff but a cell on the other side doesn't
        assert!(next_to_cliff(&sea, Cell { q: 0, r: 0 }));
        assert!(!next_to_cliff(&sea, Cell { q: -2, r: 0 }));
    }

    #[test]
    fn treasure_follows_the_rules() {
        let params = Params::default();
        // generates some test worlds
        for seed in 0..10 {
            let mut sea = empty_sea(params.archipelago_radius);
            let forbidden = forbidden_cells(&sea, params.archipelago_radius);
            let treasure = place_everything_and_treasure(seed, &params, &mut sea).unwrap();

            // checks that the treasure is on clear water
            assert_eq!(sea.get(&treasure), Some(&Terrain::Clear));
            // checks that the treasure is not a corner or next to one
            assert!(!forbidden.contains(&treasure));
            // checks that the treasure is not next to land
            for n in treasure.neighbours() {
                assert!(!matches!(sea.get(&n), Some(Terrain::Island(_) | Terrain::Cliff)));
            }
        }
    }

    #[test]
    fn place_treasure_is_deterministic() {
        let params = Params::default();
        let mut sea_a = empty_sea(params.archipelago_radius);
        let mut sea_b = empty_sea(params.archipelago_radius);
        let result_a = place_everything_and_treasure(7, &params, &mut sea_a);
        let result_b = place_everything_and_treasure(7, &params, &mut sea_b);
        assert_eq!(result_a, result_b);
    }
}

mod clues {
    use super::*;

    // helper function: builds a whole sea and returns the treasure and the clues
    fn world_with_clues(seed: Seed, params: &Params) -> (Cell, Vec<Clue>) {
        let mut sea = empty_sea(params.archipelago_radius);
        let forbidden = forbidden_cells(&sea, params.archipelago_radius);
        let mut generator = ChaCha12Rng::seed_from_u64(seed);
        let islands = place_islands(&mut generator, params, &mut sea, &forbidden).unwrap();
        place_cliffs(&mut generator, params, &mut sea, &forbidden).unwrap();
        place_rocks(&mut generator, params, &mut sea, &forbidden).unwrap();
        let treasure = place_treasure(&mut generator, &sea, &forbidden).unwrap();
        let clues = make_clues(&mut generator, &sea, &islands, treasure);
        (treasure, clues)
    }

    #[test]
    fn within_clue_holds_on_the_treasure() {
        let treasure = Cell { q: 2, r: -1 };
        let clue = within_clue(Cell { q: -3, r: 1 }, treasure);
        assert!(clue.holds(treasure));
    }

    #[test]
    fn beyond_clue_holds_on_the_treasure() {
        let treasure = Cell { q: 2, r: -1 };
        let clue = beyond_clue(Cell { q: -3, r: 1 }, treasure).unwrap();
        assert!(clue.holds(treasure));
    }

    #[test]
    fn beyond_clue_on_the_treasure_is_none() {
        let treasure = Cell { q: 2, r: -1 };
        assert_eq!(beyond_clue(treasure, treasure), None);
    }

    #[test]
    fn half_plane_clues_are_six_and_all_hold() {
        let treasure = Cell { q: 2, r: -1 };
        let clues = half_plane_clues(treasure);
        assert_eq!(clues.len(), 6);
        for clue in clues {
            assert!(clue.holds(treasure));
        }
    }

    #[test]
    fn nearer_clue_puts_the_nearest_cell_first() {
        let treasure = Cell { q: 0, r: 0 };
        let near = Cell { q: 1, r: 0 };
        let far = Cell { q: 3, r: 0 };
        // same clue whatever the order of the two cells
        assert_eq!(nearer_clue(near, far, treasure), Some(Clue::Nearer { a: near, b: far }));
        assert_eq!(nearer_clue(far, near, treasure), Some(Clue::Nearer { a: near, b: far }));
    }

    #[test]
    fn nearer_clue_with_a_tie_is_none() {
        let treasure = Cell { q: 0, r: 0 };
        // both at distance 2
        assert_eq!(nearer_clue(Cell { q: 2, r: 0 }, Cell { q: -2, r: 0 }, treasure), None);
    }

    #[test]
    fn every_island_gets_one_true_clue() {
        let params = Params::default();
        for seed in 0..10 {
            let (treasure, clues) = world_with_clues(seed, &params);
            assert_eq!(clues.len(), usize::from(params.island_count));
            for clue in clues {
                assert!(clue.holds(treasure));
            }
        }
    }

    #[test]
    fn no_clue_is_given_twice() {
        let params = Params::default();
        for seed in 0..10 {
            let (_, clues) = world_with_clues(seed, &params);
            for i in 0..clues.len() {
                for j in (i + 1)..clues.len() {
                    assert_ne!(clues[i], clues[j]);
                }
            }
        }
    }

    #[test]
    fn zero_islands_means_zero_clues() {
        let params = Params::default().with_island_count(0);
        let (_, clues) = world_with_clues(0, &params);
        assert_eq!(clues, Vec::new());
    }

    #[test]
    fn make_clues_is_deterministic() {
        let params = Params::default();
        assert_eq!(world_with_clues(7, &params), world_with_clues(7, &params));
    }
}

mod solvability {
    use super::*;

    #[test]
    fn no_clues_is_not_solvable() {
        let sea = empty_sea(2);
        assert!(!is_solvable(&sea, Cell { q: 0, r: 0 }, &[]));
    }

    #[test]
    fn a_clue_that_leaves_only_the_treasure_is_solvable() {
        let sea = empty_sea(2);
        let treasure = Cell { q: 0, r: 0 };
        // a disc of radius 0 around the treasure is the treasure itself
        let clue = Clue::Within {
            centre: treasure,
            radius: 0,
        };
        assert!(is_solvable(&sea, treasure, &[clue]));
    }

    #[test]
    fn default_params_give_a_world() {
        let params = Params::default();
        for seed in 0..5 {
            let world = generate(seed, &params).unwrap();
            assert_eq!(world.islands.len(), usize::from(params.island_count));
            // every island clue is true for the treasure
            for island in &world.islands {
                assert!(island.clue.holds(world.treasure));
            }
        }
    }

    #[test]
    fn zero_islands_is_unsolvable() {
        let params = Params::default()
            .with_archipelago_radius(10)
            .with_vision_range(1)
            .with_island_count(0)
            .with_cliff_count(0)
            .with_rock_count(0);
        assert_eq!(generate(0, &params).unwrap_err(), GenError::Unsolvable);
    }

    #[test]
    fn radius_1_has_no_room_for_the_treasure() {
        let params = Params::default()
            .with_archipelago_radius(1)
            .with_vision_range(0)
            .with_island_count(0)
            .with_cliff_count(0)
            .with_rock_count(0);
        assert_eq!(
            generate(0, &params).unwrap_err(),
            GenError::CantPlace {
                item: GenErrItem::Treasure
            }
        );
    }

    #[test]
    fn generate_is_deterministic() {
        let params = Params::default();
        // World cant be compared directly, so we compare how it is printed
        let world_a = format!("{:?}", generate(3, &params));
        let world_b = format!("{:?}", generate(3, &params));
        assert_eq!(world_a, world_b);
    }
}
