//! Archipelago generation
use rand::rngs::ChaCha12Rng;
use rand::seq::SliceRandom;
use rand::{Rng, RngExt, SeedableRng};
use std::collections::{BTreeMap, BTreeSet};

//dependencies from the Common Code
use common::clues::Clue;
use common::geometry::{Cell, DefaultMap, Terrain};
use common::shared::{IslandId, Params, Seed};

// delete after the wg merges the conformance branch
use crate::wg::{GenErrItem, GenError};

#[cfg(test)]
mod tests;

/// The world that the generation function produces
#[derive(Debug, Clone)]
pub struct World {
    /// The map of the archipelago
    pub map: DefaultMap,
    /// The treasure cell
    pub treasure: Cell,
    /// The islands of the archipelago sorted by their id
    pub islands: Vec<IslandSpec>,
    /// Seed of thewind
    pub weather_seed: Seed,
}

/// What generation decides about one Island.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IslandSpec {
    /// The idetentifer of the island
    pub id: IslandId,
    /// The cells of land that the Island occupies
    pub footprint: BTreeSet<Cell>,
    /// The full strenght clue
    pub clue: Clue,
    /// The randomness behevior seed for the island generated from the world seed
    pub seed: Seed,
}

/// Generates the Archipelago
/// # Errors
/// Returns a `GenError` if the params are refues or the world not valid
// TODO: make pub(crate) when the Chart::generate calls it
pub fn generate(seed: Seed, params: &Params) -> Result<World, GenError> {
    // checks that the ships cant see each other at the start of the game
    if params.archipelago_radius <= params.vision_range {
        return Err(GenError::VisionRangeTooHigh);
    }

    // splits the seed into two seeds: one for the generation and one for the weather
    let (generation_seed, weather_seed) = generate_seeds(seed);

    // creates a random number generator from the generation seed
    let mut generator = ChaCha12Rng::seed_from_u64(generation_seed);

    // init the map with the archipelago radius and clear water
    let mut map: BTreeMap<Cell, Terrain> = BTreeMap::new();
    let origin = Cell { q: 0, r: 0 };
    for cell in origin.disc(params.archipelago_radius) {
        map.insert(cell, Terrain::Clear);
    }

    // the forbitten cells: corners and their neighbours
    let forbidden = forbidden_cells(&map, params.archipelago_radius);

    // placing the islands int the map
    let islands = place_islands(&mut generator, params, &mut map, &forbidden)?;

    //placing the cliffs in the map
    place_cliffs(&mut generator, params, &mut map, &forbidden)?;

    // placing the rocks in the map
    place_rocks(&mut generator, params, &mut map, &forbidden)?;

    // check that water is connected
    if !water_connected(&map) {
        return Err(GenError::WaterNotConnected);
    }

    // placing the treasure
    let treasure = place_treasure(&mut generator, &map, &forbidden)?;

    let _ = (islands, weather_seed, treasure); // remove once used
    Err(GenError::Unsolvable) // placeholder
}

/// Splits the game seed into `(generation_seed, weather_seed)`;
///
/// Portable and deterministic: given the same seed it always returns the same pair
///
/// Uses `ChaCha12Rng`: cryptographically secure (the public weather seed does not reveal the
/// generation seed)
fn generate_seeds(seed: Seed) -> (Seed, Seed) {
    let mut generator = ChaCha12Rng::seed_from_u64(seed);
    let generation_seed = generator.next_u64();
    let weather_seed = generator.next_u64();
    (generation_seed, weather_seed)
}

/// Returns the forbidden cells: corners of the sea and every cell
/// that is next to a corner that is inside the sea.
fn forbidden_cells(map: &BTreeMap<Cell, Terrain>, radius: u32) -> BTreeSet<Cell> {
    let r = radius.cast_signed();
    let corners = [
        Cell { q: r, r: 0 },
        Cell { q: r, r: -r },
        Cell { q: 0, r: -r },
        Cell { q: -r, r: 0 },
        Cell { q: -r, r },
        Cell { q: 0, r },
    ];

    let mut forbidden = BTreeSet::new();
    for corner in corners {
        forbidden.insert(corner);
        for neighbour in corner.neighbours() {
            if map.contains_key(&neighbour) {
                forbidden.insert(neighbour);
            }
        }
    }

    forbidden
}

/// Places `island_count` islands
/// Idea for the generation of the islands:
/// 1. Place single cell islands in random free cells
/// 2. Grow the islands in turns, one cell at a time, until  a random target size or
///    until they cant grow more, otherwise the world wouldnt be valid
///
/// # Errors
///
/// Returns `CantPlace { item: Island }` if there is no free cell left for an island
fn place_islands(
    generator: &mut ChaCha12Rng,
    params: &Params,
    map: &mut BTreeMap<Cell, Terrain>,
    forbidden: &BTreeSet<Cell>,
) -> Result<Vec<(IslandId, BTreeSet<Cell>)>, GenError> {
    let mut islands = Vec::new();

    // Vector that contains every cell that is free for an island
    let mut free_cells = Vec::new();
    for &cell in map.keys() {
        if is_free(map, forbidden, cell) {
            free_cells.push(cell);
        }
    }

    // Setting each island in a random free cell on the map
    for id in 0..params.island_count {
        if free_cells.is_empty() {
            return Err(GenError::CantPlace {
                item: GenErrItem::Island,
            });
        }

        let index = generator.random_range(0..free_cells.len());
        let cell = free_cells[index];
        map.insert(cell, Terrain::Island(IslandId(id)));

        // the footprint of the island (starts with size 1)
        let mut footprint = BTreeSet::new();
        footprint.insert(cell);
        islands.push((IslandId(id), footprint));

        // keep only the cells that are still free now that the island is placed
        let mut still_free = Vec::new();
        for c in free_cells {
            if is_free(map, forbidden, c) {
                still_free.push(c);
            }
        }
        free_cells = still_free;
    }

    // Grow of the islands
    grow_islands(generator, params, map, forbidden, &mut islands);

    Ok(islands)
}

/// Grows every island in turns, one cell per turn, until it reaches a random
/// target size or has no cell left to grow into
/// If an island cannot grow anymore, it is skipped in the turns and it wont grow anymore
fn grow_islands(
    generator: &mut ChaCha12Rng,
    params: &Params,
    map: &mut BTreeMap<Cell, Terrain>,
    forbidden: &BTreeSet<Cell>,
    islands: &mut [(IslandId, BTreeSet<Cell>)],
) {
    if islands.is_empty() {
        return;
    }

    // count of the clear cells remaining
    let mut usable = 0;
    for (cell, terrain) in map.iter() {
        if *terrain == Terrain::Clear && !forbidden.contains(cell) {
            usable += 1;
        }
    }
    // number of islands (the size of each island is one)
    let count = islands.len();
    // random number of extra cells combined for all islands to grow into
    let mut budget = generator.random_range(0..=usable);

    // splits the budget: each island gets a random part (it can be 0), the last one gets the rest
    let mut island_budget = Vec::new();
    for i in 0..count {
        let extra = if i == count - 1 {
            budget // finishing off the budget at the last loop iterationbudget;
        } else {
            generator.random_range(0..=budget)
        };
        // counts the start cell too
        island_budget.push(1 + extra);
        budget -= extra;
    }
    // so island 0 is not always the biggest
    island_budget.shuffle(generator);

    // space for cliffs and rocks
    let reserved = usize::from(params.cliff_count) + usize::from(params.rock_count);
    // the space for the cliffs and rocks. (if a cell is good for a cliff then it s good also for a rock)
    let mut room = room_for_cliffs(map, forbidden);

    // growing the islands:
    let mut grow = true;
    while grow {
        grow = false;

        for i in 0..islands.len() {
            let id = islands[i].0;

            // every cell this island could grow into, in sorted order
            // (stays empty if the island already reached its target)
            let mut candidates = Vec::new();
            if islands[i].1.len() < island_budget[i] {
                for &cell in &islands[i].1 {
                    for n in cell.neighbours() {
                        if can_grow_into(map, forbidden, n, id) && !candidates.contains(&n) {
                            candidates.push(n);
                        }
                    }
                }
                candidates.sort();
            }

            // tries random candidates until one is placed or none are left
            let mut placed = false;
            while !placed && !candidates.is_empty() {
                let index = generator.random_range(0..candidates.len());
                let cell = candidates.remove(index);

                let free_before = free_around(map, forbidden, cell);
                map.insert(cell, Terrain::Island(id));
                let room_after = room - (free_before - free_around(map, forbidden, cell));

                // enough room left for cliffs and rocks?
                let mut ok = room_after >= reserved;
                if ok && could_split_water(map, cell) {
                    // checks only when the cell could split the water
                    ok = water_connected(map);
                }

                if ok {
                    // the cell is good: keep it
                    room = room_after;
                    islands[i].1.insert(cell);
                    grow = true;
                    placed = true;
                } else {
                    // undo: this cell would split the water or leave no room for cliffs and rocks
                    map.insert(cell, Terrain::Clear);
                }
            }
        }
    }
}

fn place_cliffs(
    generator: &mut ChaCha12Rng,
    params: &Params,
    map: &mut BTreeMap<Cell, Terrain>,
    forbidden: &BTreeSet<Cell>,
) -> Result<(), GenError> {
    // candidate cells for the cliffs: clear, not forbidden and not next to an island
    let mut candidate_cells = Vec::new();
    for &cell in map.keys() {
        if is_free(map, forbidden, cell) {
            candidate_cells.push(cell);
        }
    }

    // places `cliff_count` cliffs without splitting the water
    for _ in 0..params.cliff_count {
        let mut placed = false;
        while !placed && !candidate_cells.is_empty() {
            let random_index = generator.random_range(0..candidate_cells.len());
            let candidate_cell = candidate_cells.remove(random_index);

            // try to turn it into a cliff
            map.insert(candidate_cell, Terrain::Cliff);

            // check if it splits the water
            let mut ok = true;
            if could_split_water(map, candidate_cell) {
                ok = water_connected(map);
            }

            if ok {
                placed = true;
            } else {
                // restore the map as before
                map.insert(candidate_cell, Terrain::Clear);
            }
        }

        // no candidate left for this cliff
        if !placed {
            return Err(GenError::CantPlace {
                item: GenErrItem::Cliff,
            });
        }
    }

    Ok(())
}

/// Places `rock_count` rocks on random clear cells that are not forbiddenù
///
/// # Errors
///
/// Returns `CantPlace { item: Rock }` if there is no cell left for a rock
fn place_rocks(
    generator: &mut ChaCha12Rng,
    params: &Params,
    map: &mut BTreeMap<Cell, Terrain>,
    forbidden: &BTreeSet<Cell>,
) -> Result<(), GenError> {
    // candidate cells for the rocks: clear and not forbidden (islands nearby are fine)
    let mut candidate_cells = Vec::new();
    for (&cell, terrain) in map.iter() {
        if *terrain == Terrain::Clear && !forbidden.contains(&cell) {
            candidate_cells.push(cell);
        }
    }

    // places `rock_count` rocks without splitting the clear water
    for _ in 0..params.rock_count {
        let mut placed = false;
        while !placed && !candidate_cells.is_empty() {
            let random_index = generator.random_range(0..candidate_cells.len());
            let candidate_cell = candidate_cells.remove(random_index);

            // try to turn it into a rock
            map.insert(candidate_cell, Terrain::Rock);

            // check if it splits the clear water
            let mut ok = true;
            if could_split_water(map, candidate_cell) {
                ok = water_connected(map);
            }

            if ok {
                placed = true;
            } else {
                // restore the map as before
                map.insert(candidate_cell, Terrain::Clear);
            }
        }

        // no candidate left for this rock
        if !placed {
            return Err(GenError::CantPlace { item: GenErrItem::Rock });
        }
    }

    Ok(())
}

/// Returns true if a new island can start on that cell: the cell is clear,
/// not forbidden and not next to another island
fn is_free(map: &BTreeMap<Cell, Terrain>, forbidden: &BTreeSet<Cell>, cell: Cell) -> bool {
    if map.get(&cell) != Some(&Terrain::Clear) || forbidden.contains(&cell) {
        return false;
    }

    for c in cell.neighbours() {
        if matches!(map.get(&c), Some(Terrain::Island(_))) {
            return false;
        }
    }

    true
}

/// Returns true if the island can grow in the cell: the cell is clear
/// not forbidden and not next to a different island
fn can_grow_into(map: &BTreeMap<Cell, Terrain>, forbidden: &BTreeSet<Cell>, cell: Cell, id: IslandId) -> bool {
    if map.get(&cell) != Some(&Terrain::Clear) || forbidden.contains(&cell) {
        return false;
    }

    //checks that the cell is not neighbour of another island
    for c in cell.neighbours() {
        let terrain = map.get(&c);
        if matches!(terrain, Some(Terrain::Island(_))) && terrain != Some(&Terrain::Island(id)) {
            return false;
        }
    }

    true
}

/// Returns true if every clear water cell can reach every other clear water cell
/// moving only through clear water (rocks block the way)
fn water_connected(map: &BTreeMap<Cell, Terrain>) -> bool {
    let mut water = Vec::new();
    for (&cell, terrain) in map {
        // only clear water counts, rocks are not a way through
        if *terrain == Terrain::Clear {
            water.push(cell);
        }
    }

    if water.is_empty() {
        return true;
    }

    let mut visited = BTreeSet::new();
    //the visit starts from the first water cell
    let mut to_visit = vec![water[0]];
    visited.insert(water[0]);

    // takes one cell at a time until the list is empty
    while let Some(cell) = to_visit.pop() {
        for c in cell.neighbours() {
            let is_clear = map.get(&c) == Some(&Terrain::Clear);

            // a clear cell we have not seen yet: remember it and visit it later
            if is_clear && !visited.contains(&c) {
                visited.insert(c);
                to_visit.push(c);
            }
        }
    }

    // if i reached all the clear water then the water is connected
    visited.len() == water.len()
}

/// Counts the cells where a cliff could go: clear, not forbidden and not next to an island
fn room_for_cliffs(map: &BTreeMap<Cell, Terrain>, forbidden: &BTreeSet<Cell>) -> usize {
    let mut room = 0;
    for &cell in map.keys() {
        if is_free(map, forbidden, cell) {
            room += 1;
        }
    }
    room
}

/// Counts the free cells among `cell` and its 6 neighbours
fn free_around(map: &BTreeMap<Cell, Terrain>, forbidden: &BTreeSet<Cell>, cell: Cell) -> usize {
    let mut free = 0;
    if is_free(map, forbidden, cell) {
        free += 1;
    }
    for n in cell.neighbours() {
        if is_free(map, forbidden, n) {
            free += 1;
        }
    }
    free
}

/// Returns true if turning `cell` into land could split the water
///
/// `neighbours()` goes around the cell in order, so we count the separate
/// groups of water next to it. With 0 or 1 group the water around the cell
/// stays connected
/// If there are more than 1 group the water might split
/// Note that a rock is interpreted as water but it doesn't connect the water
/// because a ship can't get through it without getting damaged
fn could_split_water(map: &BTreeMap<Cell, Terrain>, cell: Cell) -> bool {
    let around = cell.neighbours();
    let mut groups = 0;
    for i in 0..6 {
        // if this cell is clear
        if let Some(Terrain::Clear) = map.get(&around[i]) {
            let next = map.get(&around[(i + 1) % 6]);
            // if the next cell is not clear then a group of water ends here
            if next != Some(&Terrain::Clear) {
                groups += 1;
            }
        }
    }
    groups >= 2
}

/// Chooses the treasure cell at random among the cells that are clear,
///
/// # Errors
///
/// Returns `CantPlace { item: Treasure }` if no cell follows these rules
fn place_treasure(
    generator: &mut ChaCha12Rng,
    map: &BTreeMap<Cell, Terrain>,
    forbidden: &BTreeSet<Cell>,
) -> Result<Cell, GenError> {
    let mut free_cells = Vec::new();
    for &cell in map.keys() {
        if is_free(map, forbidden, cell) && !next_to_cliff(map, cell) {
            free_cells.push(cell);
        }
    }

    // no cell follows the rules: the sea is too crowded
    if free_cells.is_empty() {
        return Err(GenError::CantPlace {
            item: GenErrItem::Treasure,
        });
    }

    // picks one of the free cells at random
    let random_index = generator.random_range(0..free_cells.len());
    Ok(free_cells[random_index])
}

/// Returns true if one of the neighbours of the cell is a cliff
fn next_to_cliff(map: &BTreeMap<Cell, Terrain>, cell: Cell) -> bool {
    for c in cell.neighbours() {
        if map.get(&c) == Some(&Terrain::Cliff) {
            return true;
        }
    }

    false
}
