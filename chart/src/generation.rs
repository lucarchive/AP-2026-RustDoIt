//! Archipelago generation.
//!
//! Builds a [`World`] from a game seed and the [`Params`]:
//! 1. refuses params where the ships could see each other at the start,
//! 2. splits the seed into a generation seed and a weather seed,
//! 3. places the islands, then the cliffs, then the rocks,
//! 4. checks that the clear water is connected,
//! 5. chooses the treasure cell,
//! 6. gives each island a true clue and checks that the clues point to the treasure only.
//!
//! If an attempt fails in a way that another seed can fix, it retries with the next seed.
//!
//! Author: `TommasoCattelan`
use rand::rngs::ChaCha12Rng;
use rand::seq::SliceRandom;
use rand::{Rng, RngExt, SeedableRng};
use std::collections::{BTreeMap, BTreeSet};

// dependencies from the Common Code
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
    /// Seed of the wind
    pub weather_seed: Seed,
}

/// What generation decides about one Island.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IslandSpec {
    /// The identifier of the island
    pub id: IslandId,
    /// The cells of land that the Island occupies
    pub footprint: BTreeSet<Cell>,
    /// The full strength clue
    pub clue: Clue,
    /// The seed for the island's random behaviour, derived from the world seed
    pub seed: Seed,
}

/// How many seeds (the first one and the next ones) `generate` tries before giving up
const MAX_ATTEMPTS: u64 = 100;

/// Generates the archipelago from `seed` and `params`.
///
/// Deterministic: the same seed and params always give the same world.
/// If an attempt fails in a way another seed can fix (water not connected, unsolvable
/// clues, no cell for the treasure), it tries the next seed, up to `MAX_ATTEMPTS` times.
///
/// # Errors
///
/// - `VisionRangeTooHigh` if `archipelago_radius <= vision_range`.
/// - `CantPlace` if an island, cliff or rock cannot be placed (the sea is too crowded).
/// - The last error of the attempts if every attempt failed.
// TODO: make pub(crate) when the Chart::generate calls it
pub fn generate(seed: Seed, params: &Params) -> Result<World, GenError> {
    // the ships must not see each other at the start of the game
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
        let can_retry = matches!(
            result,
            Err(GenError::WaterNotConnected
                | GenError::Unsolvable
                | GenError::CantPlace {
                    item: GenErrItem::Treasure
                })
        );
        if !can_retry {
            done = true;
        }
        attempt += 1;
    }

    result
}

/// Tries to build the world with one generation seed.
///
/// # Errors
///
/// - `CantPlace` if an island, cliff, rock or the treasure cannot be placed.
/// - `WaterNotConnected` if the clear water is split.
/// - `Unsolvable` if the clues do not leave only the treasure cell.
fn generate_attempt(generation_seed: Seed, weather_seed: Seed, params: &Params) -> Result<World, GenError> {
    // creates a random number generator from the generation seed
    let mut generator = ChaCha12Rng::seed_from_u64(generation_seed);

    // fills the whole archipelago with clear water
    let mut map: BTreeMap<Cell, Terrain> = BTreeMap::new();
    let origin = Cell { q: 0, r: 0 };
    for cell in origin.disc(params.archipelago_radius) {
        map.insert(cell, Terrain::Clear);
    }

    // the forbidden cells: corners and their neighbours
    let forbidden = forbidden_cells(&map, params.archipelago_radius);

    // places the islands on the map
    let islands = place_islands(&mut generator, params, &mut map, &forbidden)?;

    // places the cliffs on the map
    place_cliffs(&mut generator, params, &mut map, &forbidden)?;

    // places the rocks on the map
    place_rocks(&mut generator, params, &mut map, &forbidden)?;

    // checks that the clear water is connected
    if !water_connected(&map) {
        return Err(GenError::WaterNotConnected);
    }

    // places the treasure
    let treasure = place_treasure(&mut generator, &map, &forbidden)?;

    // gives a clue to each island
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

/// Returns true if the clues together leave exactly one water cell, and it is the treasure.
fn is_solvable(map: &BTreeMap<Cell, Terrain>, treasure: Cell, clues: &[Clue]) -> bool {
    let mut remaining_cells = Vec::new();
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
                remaining_cells.push(cell);
            }
        }
    }

    // only one cell is left, and it is the treasure
    remaining_cells.len() == 1 && remaining_cells[0] == treasure
}

/// Puts everything together in the final `World` and gives each island its own seed.
///
/// # Panics
///
/// - If `clues` has fewer elements than `islands`.
/// - If `DefaultMap::try_new` refuses the map (it should not: the map is the disc of `radius`).
fn build_world(
    generator: &mut ChaCha12Rng,
    map: BTreeMap<Cell, Terrain>,
    islands: Vec<(IslandId, BTreeSet<Cell>)>,
    clues: &[Clue],
    treasure: Cell,
    weather_seed: Seed,
    radius: u32,
) -> World {
    let mut island_specs = Vec::new();
    for (island_index, (id, footprint)) in islands.into_iter().enumerate() {
        let clue = clues[island_index];
        // seed for the randomness of this single island
        let island_seed = generator.next_u64();
        island_specs.push(IslandSpec {
            id,
            footprint,
            clue,
            seed: island_seed,
        });
    }

    let map = DefaultMap::try_new(radius, map).unwrap();

    World {
        map,
        treasure,
        islands: island_specs,
        weather_seed,
    }
}

/// Splits the game seed into `(generation_seed, weather_seed)`.
///
/// Portable and deterministic: given the same seed it always returns the same pair.
///
/// Uses `ChaCha12Rng`: cryptographically secure (the public weather seed does not reveal the
/// generation seed).
fn generate_seeds(seed: Seed) -> (Seed, Seed) {
    let mut generator = ChaCha12Rng::seed_from_u64(seed);
    let generation_seed = generator.next_u64();
    let weather_seed = generator.next_u64();
    (generation_seed, weather_seed)
}

/// Returns the forbidden cells: the 6 corners of the sea and every neighbour
/// of a corner that is inside the sea.
fn forbidden_cells(map: &BTreeMap<Cell, Terrain>, radius: u32) -> BTreeSet<Cell> {
    let signed_radius = radius.cast_signed();
    let corners = [
        Cell { q: signed_radius, r: 0 },
        Cell {
            q: signed_radius,
            r: -signed_radius,
        },
        Cell {
            q: 0,
            r: -signed_radius,
        },
        Cell {
            q: -signed_radius,
            r: 0,
        },
        Cell {
            q: -signed_radius,
            r: signed_radius,
        },
        Cell { q: 0, r: signed_radius },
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

/// Places `island_count` islands on the map and returns their ids and footprints.
///
/// How it works:
/// 1. Places single cell islands on random free cells.
/// 2. Grows the islands in turns, one cell at a time, until they reach a random target size
///    or cannot grow anymore without making the world invalid.
///
/// # Errors
///
/// Returns `CantPlace { item: Island }` if there is no free cell left for an island.
fn place_islands(
    generator: &mut ChaCha12Rng,
    params: &Params,
    map: &mut BTreeMap<Cell, Terrain>,
    forbidden: &BTreeSet<Cell>,
) -> Result<Vec<(IslandId, BTreeSet<Cell>)>, GenError> {
    let mut islands = Vec::new();

    // every cell where an island could start
    let mut free_cells = Vec::new();
    for &cell in map.keys() {
        if is_free(map, forbidden, cell) {
            free_cells.push(cell);
        }
    }

    // puts each island on a random free cell of the map
    for id in 0..params.island_count {
        if free_cells.is_empty() {
            return Err(GenError::CantPlace {
                item: GenErrItem::Island,
            });
        }

        let random_index = generator.random_range(0..free_cells.len());
        let start_cell = free_cells[random_index];
        map.insert(start_cell, Terrain::Island(IslandId(id)));

        // the footprint of the island (starts with size 1)
        let mut footprint = BTreeSet::new();
        footprint.insert(start_cell);
        islands.push((IslandId(id), footprint));

        // keeps only the cells that are still free now that the island is placed
        let mut still_free = Vec::new();
        for cell in free_cells {
            if is_free(map, forbidden, cell) {
                still_free.push(cell);
            }
        }
        free_cells = still_free;
    }

    // grows the islands
    grow_islands(generator, params, map, forbidden, &mut islands);

    Ok(islands)
}

/// Grows every island in turns, one cell per turn, until it reaches a random
/// target size or has no cell left to grow into.
///
/// A cell is kept only if the clear water stays connected and there is still room
/// for `cliff_count + rock_count` cells. An island that cannot grow is skipped.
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

    // number of clear cells that are not forbidden
    let mut usable_cells = 0;
    for (cell, terrain) in map.iter() {
        if *terrain == Terrain::Clear && !forbidden.contains(cell) {
            usable_cells += 1;
        }
    }
    // number of islands (each one has size 1 now)
    let island_count = islands.len();
    // random number of extra cells, shared by all the islands, to grow into
    let mut extra_cells_budget = generator.random_range(0..=usable_cells);

    // splits the budget: each island gets a random part (it can be 0), the last one gets the rest
    let mut target_sizes = Vec::new();
    for island_index in 0..island_count {
        let extra_cells = if island_index == island_count - 1 {
            extra_cells_budget // the last island takes what is left of the budget
        } else {
            generator.random_range(0..=extra_cells_budget)
        };
        // counts the start cell too
        target_sizes.push(1 + extra_cells);
        extra_cells_budget -= extra_cells;
    }
    // so island 0 is not always the biggest
    target_sizes.shuffle(generator);

    // cells to keep for the cliffs and rocks
    let reserved_cells = usize::from(params.cliff_count) + usize::from(params.rock_count);
    // cells where a cliff could go (a cell that is good for a cliff is also good for a rock)
    let mut cliff_room = room_for_cliffs(map, forbidden);

    // grows the islands until no island grew in a whole turn
    let mut any_island_grew = true;
    while any_island_grew {
        any_island_grew = false;

        for island_index in 0..islands.len() {
            let id = islands[island_index].0;

            // every cell this island could grow into, in sorted order
            // (stays empty if the island already reached its target)
            let mut candidates = Vec::new();
            if islands[island_index].1.len() < target_sizes[island_index] {
                for &cell in &islands[island_index].1 {
                    for neighbour in cell.neighbours() {
                        if can_grow_into(map, forbidden, neighbour, id) && !candidates.contains(&neighbour) {
                            candidates.push(neighbour);
                        }
                    }
                }
                candidates.sort();
            }

            // tries random candidates until one is placed or none are left
            let mut placed = false;
            while !placed && !candidates.is_empty() {
                let random_index = generator.random_range(0..candidates.len());
                let candidate_cell = candidates.remove(random_index);

                let free_before = free_around(map, forbidden, candidate_cell);
                map.insert(candidate_cell, Terrain::Island(id));
                let room_after = cliff_room - (free_before - free_around(map, forbidden, candidate_cell));

                // enough room left for cliffs and rocks?
                let mut is_valid = room_after >= reserved_cells;
                if is_valid && could_split_water(map, candidate_cell) {
                    // checks the whole map only when the cell could split the water
                    is_valid = water_connected(map);
                }

                if is_valid {
                    // the cell is good: keep it
                    cliff_room = room_after;
                    islands[island_index].1.insert(candidate_cell);
                    any_island_grew = true;
                    placed = true;
                } else {
                    // undo: this cell would split the water or leave no room for cliffs and rocks
                    map.insert(candidate_cell, Terrain::Clear);
                }
            }
        }
    }
}

/// Places `cliff_count` cliffs on random free cells (clear, not forbidden and not next
/// to an island) without splitting the clear water.
///
/// # Errors
///
/// Returns `CantPlace { item: Cliff }` if there is no cell left for a cliff.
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

            // tries to turn it into a cliff
            map.insert(candidate_cell, Terrain::Cliff);

            // checks if it splits the water
            let mut is_valid = true;
            if could_split_water(map, candidate_cell) {
                is_valid = water_connected(map);
            }

            if is_valid {
                placed = true;
            } else {
                // restores the map as before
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

/// Places `rock_count` rocks on random clear cells that are not forbidden,
/// without splitting the clear water.
///
/// # Errors
///
/// Returns `CantPlace { item: Rock }` if there is no cell left for a rock.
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

            // tries to turn it into a rock
            map.insert(candidate_cell, Terrain::Rock);

            // checks if it splits the clear water
            let mut is_valid = true;
            if could_split_water(map, candidate_cell) {
                is_valid = water_connected(map);
            }

            if is_valid {
                placed = true;
            } else {
                // restores the map as before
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

/// Returns true if the cell is free: clear, not forbidden and not next to any island.
///
/// A free cell can host a new island, a cliff or the treasure.
fn is_free(map: &BTreeMap<Cell, Terrain>, forbidden: &BTreeSet<Cell>, cell: Cell) -> bool {
    if map.get(&cell) != Some(&Terrain::Clear) || forbidden.contains(&cell) {
        return false;
    }

    for neighbour in cell.neighbours() {
        if matches!(map.get(&neighbour), Some(Terrain::Island(_))) {
            return false;
        }
    }

    true
}

/// Returns true if island `id` can grow into the cell: the cell is clear,
/// not forbidden and not next to a different island.
fn can_grow_into(map: &BTreeMap<Cell, Terrain>, forbidden: &BTreeSet<Cell>, cell: Cell, id: IslandId) -> bool {
    if map.get(&cell) != Some(&Terrain::Clear) || forbidden.contains(&cell) {
        return false;
    }

    // checks that the cell is not a neighbour of another island
    for neighbour in cell.neighbours() {
        let terrain = map.get(&neighbour);
        if matches!(terrain, Some(Terrain::Island(_))) && terrain != Some(&Terrain::Island(id)) {
            return false;
        }
    }

    true
}

/// Returns true if every clear water cell can reach every other clear water cell
/// moving only through clear water (rocks block the way).
///
/// A map with no clear water counts as connected.
fn water_connected(map: &BTreeMap<Cell, Terrain>) -> bool {
    let mut clear_cells = Vec::new();
    for (&cell, terrain) in map {
        // only clear water counts, rocks are not a way through
        if *terrain == Terrain::Clear {
            clear_cells.push(cell);
        }
    }

    if clear_cells.is_empty() {
        return true;
    }

    let mut visited = BTreeSet::new();
    // the visit starts from the first clear cell
    let mut to_visit = vec![clear_cells[0]];
    visited.insert(clear_cells[0]);

    // takes one cell at a time until the list is empty
    while let Some(cell) = to_visit.pop() {
        for neighbour in cell.neighbours() {
            let is_clear = map.get(&neighbour) == Some(&Terrain::Clear);

            // a clear cell we have not seen yet: remember it and visit it later
            if is_clear && !visited.contains(&neighbour) {
                visited.insert(neighbour);
                to_visit.push(neighbour);
            }
        }
    }

    // if we reached all the clear water then the water is connected
    visited.len() == clear_cells.len()
}

/// Counts the cells where a cliff could go: clear, not forbidden and not next to an island.
fn room_for_cliffs(map: &BTreeMap<Cell, Terrain>, forbidden: &BTreeSet<Cell>) -> usize {
    let mut free_cells = 0;
    for &cell in map.keys() {
        if is_free(map, forbidden, cell) {
            free_cells += 1;
        }
    }
    free_cells
}

/// Counts the free cells among `cell` and its 6 neighbours.
fn free_around(map: &BTreeMap<Cell, Terrain>, forbidden: &BTreeSet<Cell>, cell: Cell) -> usize {
    let mut free_cells = 0;
    if is_free(map, forbidden, cell) {
        free_cells += 1;
    }
    for neighbour in cell.neighbours() {
        if is_free(map, forbidden, neighbour) {
            free_cells += 1;
        }
    }
    free_cells
}

/// Returns true if turning `cell` into land could split the clear water.
///
/// `neighbours()` goes around the cell in order, so we count the separate
/// groups of clear water next to it. With 0 or 1 group the water around the cell
/// stays connected; with 2 or more groups the water might split.
///
/// A rock counts as water, but it does not connect the water
/// because a ship can't sail through it without getting damaged.
fn could_split_water(map: &BTreeMap<Cell, Terrain>, cell: Cell) -> bool {
    let neighbours = cell.neighbours();
    let mut water_groups = 0;
    for index in 0..6 {
        // if this neighbour is clear
        if let Some(Terrain::Clear) = map.get(&neighbours[index]) {
            let next_terrain = map.get(&neighbours[(index + 1) % 6]);
            // if the next neighbour is not clear then a group of water ends here
            if next_terrain != Some(&Terrain::Clear) {
                water_groups += 1;
            }
        }
    }
    water_groups >= 2
}

/// Chooses the treasure cell at random among the free cells that are not next to a cliff.
///
/// # Errors
///
/// Returns `CantPlace { item: Treasure }` if no cell follows these rules.
fn place_treasure(
    generator: &mut ChaCha12Rng,
    map: &BTreeMap<Cell, Terrain>,
    forbidden: &BTreeSet<Cell>,
) -> Result<Cell, GenError> {
    let mut candidate_cells = Vec::new();
    for &cell in map.keys() {
        if is_free(map, forbidden, cell) && !next_to_cliff(map, cell) {
            candidate_cells.push(cell);
        }
    }

    // no cell follows the rules: the sea is too crowded
    if candidate_cells.is_empty() {
        return Err(GenError::CantPlace {
            item: GenErrItem::Treasure,
        });
    }

    // picks one of the candidate cells at random
    let random_index = generator.random_range(0..candidate_cells.len());
    Ok(candidate_cells[random_index])
}

/// Returns true if one of the neighbours of the cell is a cliff.
fn next_to_cliff(map: &BTreeMap<Cell, Terrain>, cell: Cell) -> bool {
    for neighbour in cell.neighbours() {
        if map.get(&neighbour) == Some(&Terrain::Cliff) {
            return true;
        }
    }

    false
}

/// `Within` clue: the smallest disc around `centre` with the treasure inside.
fn within_clue(centre: Cell, treasure: Cell) -> Clue {
    let radius = centre.distance(treasure);
    Clue::Within { centre, radius }
}

/// `Beyond` clue: the biggest disc around `centre` with the treasure outside.
///
/// Returns `None` if the treasure is on the centre.
fn beyond_clue(centre: Cell, treasure: Cell) -> Option<Clue> {
    let distance = centre.distance(treasure);
    if distance == 0 {
        return None;
    }
    let radius = distance - 1;
    Some(Clue::Beyond { centre, radius })
}

/// `HalfPlane` clues: the 6 clues through the treasure (3 axes, 2 directions each).
fn half_plane_clues(treasure: Cell) -> Vec<Clue> {
    let axes = [(Axis::Q, treasure.q), (Axis::R, treasure.r), (Axis::S, treasure.s())];
    let mut clues = Vec::new();
    for (axis, treasure_coordinate) in axes {
        let bound = Bound::AtLeast(treasure_coordinate);
        clues.push(Clue::HalfPlane { axis, bound });
        let bound = Bound::AtMost(treasure_coordinate);
        clues.push(Clue::HalfPlane { axis, bound });
    }
    clues
}

/// `Nearer` clue between two cells: `a` is the one nearer to the treasure.
///
/// Returns `None` if both cells are at the same distance from the treasure.
fn nearer_clue(first: Cell, second: Cell, treasure: Cell) -> Option<Clue> {
    let first_distance = first.distance(treasure);
    let second_distance = second.distance(treasure);
    if first_distance == second_distance {
        return None;
    }
    if first_distance < second_distance {
        Some(Clue::Nearer { a: first, b: second })
    } else {
        Some(Clue::Nearer { a: second, b: first })
    }
}

/// Gives one true clue to each island, in the same order as `islands`.
///
/// Each clue tries to cut the possible cells in half; the last one tries to leave only the treasure.
fn make_clues(
    generator: &mut ChaCha12Rng,
    map: &BTreeMap<Cell, Terrain>,
    islands: &[(IslandId, BTreeSet<Cell>)],
    treasure: Cell,
) -> Vec<Clue> {
    // cells where the treasure could be: at the start, all the water
    let mut possible_cells = Vec::new();
    for (&cell, terrain) in map {
        if terrain.is_water() {
            possible_cells.push(cell);
        }
    }

    // a random kind of clue for each island
    let mut clue_kinds = Vec::new();
    for _ in 0..islands.len() {
        clue_kinds.push(generator.random_range(0..4));
    }

    let mut clues = Vec::new();
    for (island_index, (id, footprint)) in islands.iter().enumerate() {
        let candidates = candidate_clues(islands, *id, footprint, treasure, clue_kinds[island_index]);
        // each clue should cut about half, the last one must leave only the treasure
        let mut target_cells = possible_cells.len() / 2;
        if island_index + 1 == islands.len() {
            target_cells = 1;
        }
        let chosen_clue = best_clue(&candidates, &possible_cells, &clues, target_cells);

        // keeps the cells where the clue holds
        let mut still_possible = Vec::new();
        for cell in possible_cells {
            if chosen_clue.holds(cell) {
                still_possible.push(cell);
            }
        }
        possible_cells = still_possible;
        clues.push(chosen_clue);
    }

    clues
}

/// Returns the true clues of one kind that island `id` can give.
///
/// Kinds: 0 = `Within`, 1 = `Beyond`, 2 = `HalfPlane`, 3 = `Nearer`.
/// Falls back to the `HalfPlane` clues if there is no clue of the chosen kind,
/// so the result is never empty.
fn candidate_clues(
    islands: &[(IslandId, BTreeSet<Cell>)],
    id: IslandId,
    footprint: &BTreeSet<Cell>,
    treasure: Cell,
    kind: usize,
) -> Vec<Clue> {
    // half planes don't need the island cells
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

/// Returns the candidate that leaves the number of possible cells closest to `target`,
/// skipping clues already given.
///
/// If every candidate was already given, returns the first candidate.
///
/// # Panics
///
/// Panics if `candidates` is empty.
fn best_clue(candidates: &[Clue], possible: &[Cell], given: &[Clue], target: usize) -> Clue {
    let mut best_candidate = candidates[0];
    let mut best_distance = usize::MAX;

    for &clue in candidates {
        // cells left with this clue
        let mut cells_left: usize = 0;
        for &cell in possible {
            if clue.holds(cell) {
                cells_left += 1;
            }
        }

        // how far this clue is from the target
        let distance_from_target = cells_left.abs_diff(target);
        if distance_from_target < best_distance && !given.contains(&clue) {
            best_candidate = clue;
            best_distance = distance_from_target;
        }
    }

    best_candidate
}
