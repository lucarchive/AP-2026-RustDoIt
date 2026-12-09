//! Archipelago generation
use rand::rngs::ChaCha12Rng;
use rand::seq::SliceRandom;
use rand::{Rng, RngExt, SeedableRng};
use std::collections::{BTreeMap, BTreeSet};

//dependencies from the Common Code
use common::clues::{Axis, Bound, Clue};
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

// how many times to advance the seed
const MAX_ATTEMPTS: u64 = 100;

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

    // if a world fails we throw it away and try the next seed
    let mut result = Err(GenError::Unsolvable);
    let mut attempt = 0;
    let mut done = false;
    while !done && attempt < MAX_ATTEMPTS {
        result = generate_attempt(generation_seed.wrapping_add(attempt), weather_seed, params);

        // only these errors can be fixed with another seed
        let retry = matches!(
            result,
            Err(GenError::WaterNotConnected
                | GenError::Unsolvable
                | GenError::CantPlace {
                    item: GenErrItem::Treasure
                })
        );
        if !retry {
            done = true;
        }
        attempt += 1;
    }

    result
}

/// tryies to build the world with the given seed
///
/// # Errors
///
/// Returns the `GenError` if the generations doesnt work out
fn generate_attempt(generation_seed: Seed, weather_seed: Seed, params: &Params) -> Result<World, GenError> {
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

    // giving the clue for each island
    let clues = make_clues(&mut generator, &map, &islands, treasure);

    // the clues together must leave only the treasure
    if !is_solvable(&map, treasure, &clues) {
        return Err(GenError::Unsolvable);
    }

    Ok(build_world(
        &mut generator,
        map,
        islands,
        &clues,
        treasure,
        weather_seed,
        params.archipelago_radius,
    ))
}

/// checks if the clues togheter indicate the treasure on a single water cell
fn is_solvable(map: &BTreeMap<Cell, Terrain>, treasure: Cell, clues: &[Clue]) -> bool {
    let mut left = Vec::new();
    for (&cell, terrain) in map {
        if terrain.is_water() {
            // does every clue hold on this cell?
            let mut all_hold = true;
            for clue in clues {
                if !clue.holds(cell) {
                    all_hold = false;
                }
            }
            if all_hold {
                left.push(cell);
            }
        }
    }

    // only one cell is left, and it is the treasure
    left.len() == 1 && left[0] == treasure
}

/// Puts everything together in the final `World`
fn build_world(
    generator: &mut ChaCha12Rng,
    map: BTreeMap<Cell, Terrain>,
    islands: Vec<(IslandId, BTreeSet<Cell>)>,
    clues: &[Clue],
    treasure: Cell,
    weather_seed: Seed,
    radius: u32,
) -> World {
    let mut specs = Vec::new();
    for (i, (id, footprint)) in islands.into_iter().enumerate() {
        let clue = clues[i];
        // seed for the randomness of the single islands
        let seed = generator.next_u64();
        specs.push(IslandSpec {
            id,
            footprint,
            clue,
            seed,
        });
    }

    let map = DefaultMap::try_new(radius, map).unwrap();

    World {
        map,
        treasure,
        islands: specs,
        weather_seed,
    }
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

/// Within clue: smallest disc around `centre` with the treasure inside
fn within_clue(centre: Cell, treasure: Cell) -> Clue {
    let radius = centre.distance(treasure);
    Clue::Within { centre, radius }
}

/// Beyond clue: biggest disc around `centre` with the treasure outside.
/// None if the treasure is on the centre
fn beyond_clue(centre: Cell, treasure: Cell) -> Option<Clue> {
    let distance = centre.distance(treasure);
    if distance == 0 {
        return None;
    }
    let radius = distance - 1;
    Some(Clue::Beyond { centre, radius })
}

/// `HalfPlane` clues: the 6 clues (3 axis with 2 direction for each)
fn half_plane_clues(treasure: Cell) -> Vec<Clue> {
    let axes = [(Axis::Q, treasure.q), (Axis::R, treasure.r), (Axis::S, treasure.s())];
    let mut clues = Vec::new();
    for (axis, value) in axes {
        let bound = Bound::AtLeast(value);
        clues.push(Clue::HalfPlane { axis, bound });
        let bound = Bound::AtMost(value);
        clues.push(Clue::HalfPlane { axis, bound });
    }
    clues
}

/// Nearer clue: `a` is the cell nearer to the treasure.
/// None if they are at the same distance
fn nearer_clue(x: Cell, y: Cell, treasure: Cell) -> Option<Clue> {
    let distance_x = x.distance(treasure);
    let distance_y = y.distance(treasure);
    if distance_x == distance_y {
        return None;
    }
    if distance_x < distance_y {
        Some(Clue::Nearer { a: x, b: y })
    } else {
        Some(Clue::Nearer { a: y, b: x })
    }
}

/// Gives one true clue to each island
fn make_clues(
    generator: &mut ChaCha12Rng,
    map: &BTreeMap<Cell, Terrain>,
    islands: &[(IslandId, BTreeSet<Cell>)],
    treasure: Cell,
) -> Vec<Clue> {
    // cells where the treasure could be, at the start all the water
    let mut possible = Vec::new();
    for (&cell, terrain) in map {
        if terrain.is_water() {
            possible.push(cell);
        }
    }

    // a random kind of clue for each island
    let mut kinds = Vec::new();
    for _ in 0..islands.len() {
        kinds.push(generator.random_range(0..4));
    }

    let mut clues = Vec::new();
    for (i, (id, footprint)) in islands.iter().enumerate() {
        let candidates = candidate_clues(islands, *id, footprint, treasure, kinds[i]);
        // each clue should cut about half, the last one must leave only the treasure
        let mut target = possible.len() / 2;
        if i + 1 == islands.len() {
            target = 1;
        }
        let best = best_clue(&candidates, &possible, &clues, target);

        // keep the cells where the clue holds
        let mut still_possible = Vec::new();
        for cell in possible {
            if best.holds(cell) {
                still_possible.push(cell);
            }
        }
        possible = still_possible;
        clues.push(best);
    }

    clues
}

/// The true clues of one kind that an island can give.
/// Kinds: 0 = Within, 1 = Beyond, 2 = `HalfPlane`, 3 = Nearer
fn candidate_clues(
    islands: &[(IslandId, BTreeSet<Cell>)],
    id: IslandId,
    footprint: &BTreeSet<Cell>,
    treasure: Cell,
    kind: usize,
) -> Vec<Clue> {
    // half planes dont need the island cells
    if kind == 2 {
        return half_plane_clues(treasure);
    }

    let mut candidates = Vec::new();

    for &cell in footprint {
        match kind {
            // disc around an island cell
            0 => candidates.push(within_clue(cell, treasure)),
            // outside a disc around an island cell
            1 => {
                if let Some(clue) = beyond_clue(cell, treasure) {
                    candidates.push(clue);
                }
            }
            // nearer to this island than to another one
            3 => {
                for (other_id, other_footprint) in islands {
                    if *other_id != id {
                        for &other_cell in other_footprint {
                            if let Some(clue) = nearer_clue(cell, other_cell, treasure) {
                                candidates.push(clue);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    // no true clue of this kind (can happen with Nearer): use a half plane
    if candidates.is_empty() {
        candidates = half_plane_clues(treasure);
    }

    candidates
}

/// Returns the candidate that leaves about `target` cells,
/// skipping clues already given
fn best_clue(candidates: &[Clue], possible: &[Cell], given: &[Clue], target: usize) -> Clue {
    let mut best = candidates[0];
    let mut best_gap = usize::MAX;

    for &clue in candidates {
        // cells left with this clue
        let mut left: usize = 0;
        for &cell in possible {
            if clue.holds(cell) {
                left += 1;
            }
        }

        // distance from the target
        let delta = left.abs_diff(target);
        if delta < best_gap && !given.contains(&clue) {
            best = clue;
            best_gap = delta;
        }
    }

    best
}
