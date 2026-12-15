//! Widths of the commit list columns (PRD story 14). The description has
//! no width of its own: it takes the space the others leave.

use ramal_core::settings::VisibleColumns;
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

impl Separator {
    /// The column at its left.
    fn left(self) -> Column {
        match self {
            Separator::AfterGraph => Column::Graph,
            Separator::AfterDescription => Column::Description,
            Separator::AfterDate => Column::Date,
            Separator::AfterAuthor => Column::Author,
        }
    }
}

/// The columns after the description, in order: the ones that can hide.
const OPTIONAL: [Column; 3] = [Column::Date, Column::Author, Column::Commit];

#[derive(Clone, Debug, PartialEq)]
pub struct Columns {
    graph: f32,
    date: f32,
    author: f32,
    commit: f32,
    visible: VisibleColumns,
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
            visible: VisibleColumns::default(),
        }
    }

    /// Which columns show (story 15). The hidden ones keep their width.
    pub fn set_visible(&mut self, visible: VisibleColumns) {
        self.visible = visible;
    }

    pub fn is_visible(&self, c: Column) -> bool {
        match c {
            Column::Graph | Column::Description => true,
            Column::Date => self.visible.date,
            Column::Author => self.visible.author,
            Column::Commit => self.visible.commit,
        }
    }

    /// The separators between the columns that show, left to right.
    pub fn separators(&self) -> Vec<Separator> {
        Separator::ALL
            .into_iter()
            .filter(|&s| {
                self.is_visible(s.left())
                    && (s == Separator::AfterGraph || self.right_of(s).is_some())
            })
            .collect()
    }

    /// The first column with a width of its own right of `sep`.
    fn right_of(&self, sep: Separator) -> Option<Column> {
        let from = match sep {
            Separator::AfterGraph => return None,
            Separator::AfterDescription => 0,
            Separator::AfterDate => 1,
            Separator::AfterAuthor => 2,
        };
        OPTIONAL[from..]
            .iter()
            .copied()
            .find(|c| self.is_visible(*c))
    }

    fn width_mut(&mut self, c: Column) -> Option<&mut f32> {
        match c {
            Column::Graph => Some(&mut self.graph),
            Column::Description => None,
            Column::Date => Some(&mut self.date),
            Column::Author => Some(&mut self.author),
            Column::Commit => Some(&mut self.commit),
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
            visible: VisibleColumns::default(),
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
        if sep == Separator::AfterGraph {
            self.graph = (self.graph + dx).max(Self::MIN_GRAPH);
            return;
        }
        let Some(right) = self.right_of(sep) else {
            return;
        };
        let left = sep.left();
        let right_width = self.width(right);
        // The description gives or takes what its neighbour does not.
        let dx = match left {
            Column::Description => dx.min(right_width - Self::MIN),
            _ => dx.clamp(Self::MIN - self.width(left), right_width - Self::MIN),
        };
        for (c, by) in [(left, dx), (right, -dx)] {
            if let Some(w) = self.width_mut(c) {
                *w += by;
            }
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
