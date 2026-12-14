//! Widths of the commit list columns (PRD story 14). The description has
//! no width of its own: it takes the space the others leave.

use ramal_core::state::ColumnWidths;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Graph,
    Description,
    Date,
    Author,
    Commit,
}

/// The draggable border between two columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Separator {
    AfterGraph,
    AfterDescription,
    AfterDate,
    AfterAuthor,
}

impl Separator {
    pub const ALL: [Separator; 4] = [
        Separator::AfterGraph,
        Separator::AfterDescription,
        Separator::AfterDate,
        Separator::AfterAuthor,
    ];

    /// Element id of the separator in the header.
    pub fn id(self) -> &'static str {
        match self {
            Separator::AfterGraph => "sep-graph",
            Separator::AfterDescription => "sep-description",
            Separator::AfterDate => "sep-date",
            Separator::AfterAuthor => "sep-author",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Columns {
    graph: f32,
    date: f32,
    author: f32,
    commit: f32,
}

impl Columns {
    pub const MIN: f32 = 40.0;
    /// The graph can shrink to almost nothing: it is clipped, as in neo.
    pub const MIN_GRAPH: f32 = 16.0;
    /// How far ← → move a focused separator.
    pub const KEY_STEP: f32 = 10.0;

    pub fn new(graph: f32) -> Self {
        Self {
            graph: graph.max(Self::MIN_GRAPH),
            date: 150.0,
            author: 150.0,
            commit: 80.0,
        }
    }

    /// The widths as saved in `state.json`.
    pub fn widths(&self) -> ColumnWidths {
        ColumnWidths {
            graph: self.graph,
            date: self.date,
            author: self.author,
            commit: self.commit,
        }
    }

    /// Saved widths, kept above the minimums.
    pub fn from_widths(w: ColumnWidths) -> Self {
        Self {
            graph: w.graph.max(Self::MIN_GRAPH),
            date: w.date.max(Self::MIN),
            author: w.author.max(Self::MIN),
            commit: w.commit.max(Self::MIN),
        }
    }

    /// Width of a fixed column. The description's is its minimum.
    pub fn width(&self, c: Column) -> f32 {
        match c {
            Column::Graph => self.graph,
            Column::Description => Self::MIN * 2.0,
            Column::Date => self.date,
            Column::Author => self.author,
            Column::Commit => self.commit,
        }
    }

    /// Moves a separator `dx` pixels to the right.
    pub fn drag(&mut self, sep: Separator, dx: f32) {
        match sep {
            Separator::AfterGraph => self.graph = (self.graph + dx).max(Self::MIN_GRAPH),
            Separator::AfterDescription => self.date = (self.date - dx).max(Self::MIN),
            Separator::AfterDate => trade(&mut self.date, &mut self.author, dx),
            Separator::AfterAuthor => trade(&mut self.author, &mut self.commit, dx),
        }
    }

    /// ← (`right == false`) or → on a focused separator.
    pub fn nudge(&mut self, sep: Separator, right: bool) {
        let step = if right {
            Self::KEY_STEP
        } else {
            -Self::KEY_STEP
        };
        self.drag(sep, step);
    }
}

/// Moves width from `right` to `left` (or back), keeping both above the
/// minimum.
fn trade(left: &mut f32, right: &mut f32, dx: f32) {
    let dx = dx.clamp(Columns::MIN - *left, *right - Columns::MIN);
    *left += dx;
    *right -= dx;
}
