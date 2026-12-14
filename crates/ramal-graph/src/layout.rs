//! Row-by-row layout with stable rows (ADR 0001).
//!
//! The layout keeps one *lane* per line that is waiting for a commit. A row
//! only depends on the rows above it and on a fixed look-ahead window of
//! `cut_after` rows below it, so a row never changes once it is emitted,
//! however many commits are appended later.
//!
//! A line from a child to a parent more than `cut_after` rows below is cut:
//! the child gets a ↓ arrow, the parent a ↑ arrow, and no lane is held in
//! between. A parent that never arrives (shallow clones, or the end of the
//! loaded history) keeps its lane down to the last row.

use std::collections::{HashMap, VecDeque};
use std::hash::Hash;

/// Index of a lane, counted from the left.
pub type Lane = u16;
/// Colour of a line, an index into the palette (the renderer wraps it).
pub type Colour = u8;

/// Look-ahead window, in rows (PRD story 18: "N≈100").
pub const DEFAULT_CUT_AFTER: u32 = 100;

/// Colour ids handed out before reusing them round-robin. A multiple of
/// the 12-colour palette, so wrapping keeps the palette order.
const COLOURS: u16 = 252;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutConfig {
    /// A line that crosses more than this many rows without reaching its
    /// commit is cut with arrows.
    pub cut_after: u32,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            cut_after: DEFAULT_CUT_AFTER,
        }
    }
}

/// How a line crosses a row. The vertex sits at the centre of the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EdgeKind {
    /// From the top border at `from` to the bottom border at `to`, passing
    /// by the vertex (`from == to` for a straight line).
    Through,
    /// From the top border at `from` into the vertex at `to`.
    In,
    /// From the vertex at `from` to the bottom border at `to`.
    Out,
    /// A cut line leaving the vertex downwards (↓). `from == to`.
    CutOut,
    /// A cut line arriving at the vertex from above (↑). `from == to`.
    CutIn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Edge {
    pub kind: EdgeKind,
    pub from: Lane,
    pub to: Lane,
    pub colour: Colour,
}

/// One laid out commit.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Row {
    pub lane: Lane,
    pub colour: Colour,
    pub edges: Vec<Edge>,
}

impl Row {
    /// Number of lanes the row needs to be drawn.
    pub fn width(&self) -> u16 {
        self.edges
            .iter()
            .map(|e| e.from.max(e.to) + 1)
            .fold(self.lane + 1, u16::max)
    }
}

#[derive(Clone, Debug)]
struct LaneState<K> {
    awaits: K,
    colour: Colour,
}

struct Pending<K> {
    id: K,
    parents: Vec<K>,
}

/// Where a parent is, seen from the row being laid out.
enum ParentAt {
    /// Within the window: a lane can wait for it.
    Near,
    /// Further than the window: the line is cut.
    Far,
    /// The history ended without it: the lane waits until the last row.
    Missing,
}

/// Streaming layout. Push commits in `--date-order` (children before their
/// parents), take the rows that are ready with [`GraphLayout::pop_ready`],
/// and call [`GraphLayout::finish`] at the end of the history.
pub struct GraphLayout<K> {
    config: LayoutConfig,
    /// Pushed commits not laid out yet; the front one is row `next_row`.
    window: VecDeque<Pending<K>>,
    /// Row of each commit in `window`.
    position: HashMap<K, u64>,
    next_row: u64,
    finished: bool,
    lanes: Vec<Option<LaneState<K>>>,
    /// Colours of cut lines still to arrive, by parent.
    arrivals: HashMap<K, Vec<Colour>>,
    rotate: u16,
}

impl<K: Eq + Hash + Clone> GraphLayout<K> {
    pub fn new(config: LayoutConfig) -> Self {
        Self {
            config,
            window: VecDeque::new(),
            position: HashMap::new(),
            next_row: 0,
            finished: false,
            lanes: Vec::new(),
            arrivals: HashMap::new(),
            rotate: 0,
        }
    }

    /// Appends the next commit of the history.
    pub fn push(&mut self, id: K, parents: impl IntoIterator<Item = K>) {
        debug_assert!(!self.finished, "push after finish");
        let row = self.next_row + self.window.len() as u64;
        self.position.insert(id.clone(), row);
        self.window.push_back(Pending {
            id,
            parents: parents.into_iter().collect(),
        });
    }

    /// Marks the end of the history: every pushed row becomes ready.
    pub fn finish(&mut self) {
        self.finished = true;
    }

    /// Rows laid out so far.
    pub fn rows_done(&self) -> u64 {
        self.next_row
    }

    /// Lays out the next row if its look-ahead window is complete.
    pub fn pop_ready(&mut self) -> Option<Row> {
        let ready = self.finished || self.window.len() as u64 > u64::from(self.config.cut_after);
        if !ready {
            return None;
        }
        let commit = self.window.pop_front()?;
        self.position.remove(&commit.id);
        let row = self.next_row;
        self.next_row += 1;
        Some(self.lay_out(row, commit))
    }

    /// Decided only from the rows below `row` (already popped from the
    /// window), never from when the caller pops it, so the result does not
    /// depend on how the history was fed.
    fn parent_at(&self, row: u64, parent: &K) -> ParentAt {
        let window_full = self.window.len() as u64 >= u64::from(self.config.cut_after);
        match self.position.get(parent) {
            Some(&p) if p > row && p - row <= u64::from(self.config.cut_after) => ParentAt::Near,
            Some(_) => ParentAt::Far,
            None if window_full => ParentAt::Far,
            None => ParentAt::Missing,
        }
    }

    fn lay_out(&mut self, row: u64, commit: Pending<K>) -> Row {
        let waiting: Vec<usize> = (0..self.lanes.len())
            .filter(|&j| {
                self.lanes[j]
                    .as_ref()
                    .is_some_and(|l| l.awaits == commit.id)
            })
            .collect();
        let arrivals = self.arrivals.remove(&commit.id).unwrap_or_default();

        let (lane, colour) = match waiting.first() {
            Some(&j) => (j, self.lanes[j].as_ref().unwrap().colour),
            None => {
                let j = self.first_free();
                let colour = match arrivals.first() {
                    Some(&c) => c,
                    None => self.claim_colour(&[]),
                };
                (j, colour)
            }
        };

        let mut through = Vec::new();
        let mut edges = Vec::new();
        for (j, state) in self.lanes.iter().enumerate() {
            let Some(state) = state else { continue };
            if state.awaits == commit.id {
                edges.push(edge(EdgeKind::In, j, lane, state.colour));
            } else {
                through.push(edge(EdgeKind::Through, j, j, state.colour));
            }
        }
        for &c in &arrivals {
            edges.push(edge(EdgeKind::CutIn, lane, lane, c));
        }
        for &j in &waiting {
            self.lanes[j] = None;
        }

        let mut used = vec![colour];
        for (k, parent) in commit.parents.into_iter().enumerate() {
            let first = k == 0;
            match self.parent_at(row, &parent) {
                ParentAt::Far => {
                    let c = if first {
                        colour
                    } else {
                        self.claim_colour(&used)
                    };
                    used.push(c);
                    edges.push(edge(EdgeKind::CutOut, lane, lane, c));
                    self.arrivals.entry(parent).or_default().push(c);
                }
                ParentAt::Near | ParentAt::Missing => {
                    if first {
                        // The first parent stays straight below its child, in
                        // the child's lane and colour, even if another lane
                        // already waits for it: they meet at the parent (neo's
                        // `traceBranch`).
                        self.lanes[lane] = Some(LaneState {
                            awaits: parent,
                            colour,
                        });
                        edges.push(edge(EdgeKind::Out, lane, lane, colour));
                        continue;
                    }
                    let awaited = self
                        .lanes
                        .iter()
                        .position(|l| l.as_ref().is_some_and(|l| l.awaits == parent));
                    match awaited {
                        // A merge joins the lane that already goes to that
                        // parent, in its colour (neo's `traceMerge`).
                        Some(j) => {
                            let c = self.lanes[j].as_ref().unwrap().colour;
                            edges.push(edge(EdgeKind::Out, lane, j, c));
                        }
                        None => {
                            let s = self.first_free();
                            let c = self.claim_colour(&used);
                            used.push(c);
                            self.lanes[s] = Some(LaneState {
                                awaits: parent,
                                colour: c,
                            });
                            edges.push(edge(EdgeKind::Out, lane, s, c));
                        }
                    }
                }
            }
        }
        while matches!(self.lanes.last(), Some(None)) {
            self.lanes.pop();
        }

        through.extend(edges);
        Row {
            lane: lane as Lane,
            colour,
            edges: through,
        }
    }

    fn first_free(&mut self) -> usize {
        match self.lanes.iter().position(Option::is_none) {
            Some(j) => j,
            None => {
                self.lanes.push(None);
                self.lanes.len() - 1
            }
        }
    }

    /// The lowest colour no active lane uses (nor `also`), like neo's
    /// colours that are free again once their branch ends.
    fn claim_colour(&mut self, also: &[Colour]) -> Colour {
        let in_use =
            |c: Colour| also.contains(&c) || self.lanes.iter().flatten().any(|l| l.colour == c);
        if let Some(c) = (0..COLOURS).map(|c| c as Colour).find(|&c| !in_use(c)) {
            return c;
        }
        self.rotate = (self.rotate + 1) % COLOURS;
        self.rotate as Colour
    }
}

fn edge(kind: EdgeKind, from: usize, to: usize, colour: Colour) -> Edge {
    let lane = |l: usize| Lane::try_from(l).expect("more than 65535 lanes");
    Edge {
        kind,
        from: lane(from),
        to: lane(to),
        colour,
    }
}
