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
}
