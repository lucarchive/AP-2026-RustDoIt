//! The sea map: the map analysed once at `Welcome`

use std::collections::BTreeMap;

use common::geometry::{Cell, Direction, Map, Terrain};
use common::shared::{IslandId, Params, Round, Seed, ShipId};
use common::wind::wind_at;

/// Index of a water cell
pub type Ci = usize;

/// The six directions, counter-clockwise from East
pub const DIRECTIONS: [Direction; 6] = [
    Direction::East,
    Direction::NorthEast,
    Direction::NorthWest,
    Direction::West,
    Direction::SouthWest,
    Direction::SouthEast,
];

/// Direction from `from` to the neighbour `a`, if they are neighbours
#[must_use]
pub fn direction(from: Cell, a: Cell) -> Option<Direction> {
    DIRECTIONS.into_iter().find(|&d| from.neighbour(d) == a)
}

/// What the ship knows about the map.
pub struct SeaMap<T: Map> {
    map: T,
    params: Params,
    me: ShipId,
    roster: Vec<ShipId>,
    wind_seed: Seed,
    start: Cell,
    cells: Vec<Cell>,
    index: BTreeMap<Cell, Ci>,
    neighbours: Vec<[Option<Ci>; 6]>,
    rock: Vec<bool>,
    islands: Vec<IslandId>,
    berths: BTreeMap<IslandId, Vec<Ci>>,
    islands_beside: Vec<Vec<IslandId>>,
    admissible: Vec<Ci>,
}

impl<T: Map> SeaMap<T> {
    /// Builds the sea map from the `Welcome` data
    #[must_use]
    pub fn new(map: T, params: Params, me: ShipId, roster: Vec<ShipId>, wind_seed: Seed) -> Self {
        let corners = map.corners();
        let start = corners.get(usize::from(me.0)).copied().unwrap_or(Cell { q: 0, r: 0 });

        // water cells and their index
        let cells: Vec<Cell> = map.water_cells().collect();
        let mut index = BTreeMap::new();
        for (i, &c) in cells.iter().enumerate() {
            index.insert(c, i);
        }

        // neighbours and rocks
        let mut neighbours = Vec::new();
        let mut rock = Vec::new();
        for &c in &cells {
            let mut row = [None; 6];
            for (k, &d) in DIRECTIONS.iter().enumerate() {
                row[k] = index.get(&c.neighbour(d)).copied();
            }
            neighbours.push(row);
            rock.push(map.terrain(c) == Some(Terrain::Rock));
        }

        // all islands sorted
        let mut islands = Vec::new();
        for c in (Cell { q: 0, r: 0 }).disc(map.radius()) {
            if let Some(Terrain::Island(id)) = map.terrain(c)
                && !islands.contains(&id)
            {
                islands.push(id);
            }
        }
        islands.sort();

        // berths and cells where the treasure can be
        let mut berths: BTreeMap<IslandId, Vec<Ci>> = BTreeMap::new();
        let mut islands_beside = Vec::new();
        let mut admissible = Vec::new();

        for (i, &c) in cells.iter().enumerate() {
            let mut beside = Vec::new();
            let mut touches_land = false;

            for n in c.neighbours() {
                let Some(t) = map.terrain(n) else { continue };
                if t.is_land() {
                    touches_land = true;
                }
                if let Terrain::Island(id) = t
                    && !beside.contains(&id)
                {
                    beside.push(id);
                    berths.entry(id).or_default().push(i);
                }
            }
            beside.sort();
            islands_beside.push(beside);

            // not on or next to a corner
            let mut near_corner = false;
            for corner in &corners {
                if corner.distance(c) <= 1 {
                    near_corner = true;
                }
            }

            if map.terrain(c) == Some(Terrain::Clear) && !touches_land && !near_corner {
                admissible.push(i);
            }
        }

        Self {
            map,
            params,
            me,
            roster,
            wind_seed,
            start,
            cells,
            index,
            neighbours,
            rock,
            islands,
            berths,
            islands_beside,
            admissible,
        }
    }

    /// The map
    #[must_use]
    pub fn map(&self) -> &T {
        &self.map
    }

    /// The game parameters
    #[must_use]
    pub fn params(&self) -> &Params {
        &self.params
    }

    /// Our ship id
    #[must_use]
    pub fn me(&self) -> ShipId {
        self.me
    }

    /// All ships in the game
    #[must_use]
    pub fn roster(&self) -> &[ShipId] {
        &self.roster
    }

    /// Our starting corner
    #[must_use]
    pub fn start(&self) -> Cell {
        self.start
    }

    /// Number of water cells
    #[must_use]
    pub fn water_count(&self) -> usize {
        self.cells.len()
    }

    /// Cell of index `i`
    #[must_use]
    pub fn cell(&self, i: Ci) -> Option<Cell> {
        self.cells.get(i).copied()
    }

    /// Index of cell `c`, if it is water
    #[must_use]
    pub fn index(&self, c: Cell) -> Option<Ci> {
        self.index.get(&c).copied()
    }

    /// Water neighbour of `i` in direction `d`
    #[must_use]
    pub fn neighbour(&self, i: Ci, d: Direction) -> Option<Ci> {
        let row = self.neighbours.get(i)?;
        let k = DIRECTIONS.iter().position(|&x| x == d)?;
        row.get(k).copied().flatten()
    }

    /// True if `i` is a rock
    #[must_use]
    pub fn is_rock(&self, i: Ci) -> bool {
        self.rock.get(i).copied().unwrap_or(false)
    }

    /// Wind of the round
    #[must_use]
    pub fn wind(&self, round: Round) -> Direction {
        wind_at(self.wind_seed, round)
    }

    /// False if `d` goes straight against the wind
    #[must_use]
    pub fn is_open(&self, round: Round, d: Direction) -> bool {
        d.relative_angle(self.wind(round)) != 3
    }

    /// Open directions, in the order of `DIRECTIONS`
    #[must_use]
    pub fn open_courses(&self, round: Round) -> [bool; 6] {
        let wind = self.wind(round);
        let mut open = [false; 6];
        for (k, &d) in DIRECTIONS.iter().enumerate() {
            open[k] = d.relative_angle(wind) != 3;
        }
        open
    }

    /// All islands, sorted
    #[must_use]
    pub fn islands(&self) -> &[IslandId] {
        &self.islands
    }

    /// Cells from which we can moor at `island`
    #[must_use]
    pub fn berths(&self, island: IslandId) -> &[Ci] {
        match self.berths.get(&island) {
            Some(list) => list,
            None => &[],
        }
    }

    /// Islands we can moor at from `i`
    #[must_use]
    pub fn islands_beside(&self, i: Ci) -> &[IslandId] {
        match self.islands_beside.get(i) {
            Some(list) => list,
            None => &[],
        }
    }

    /// Cells where the treasure can be
    #[must_use]
    pub fn admissible(&self) -> &[Ci] {
        &self.admissible
    }
}