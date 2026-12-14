//! Graph layout, one row at a time (ADR 0001). Pure and without I/O: it
//! sees commits as opaque keys. The exact port of neo's layout lives only
//! in this crate's tests, as an oracle.

mod ascii;
mod layout;

pub use ascii::render_ascii;
pub use layout::{Colour, DEFAULT_CUT_AFTER, Edge, EdgeKind, GraphLayout, Lane, LayoutConfig, Row};
