use std::fmt;

/// Git printed something the parser does not understand. Carries the
/// offending record so it can be logged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    pub what: &'static str,
    pub record: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "malformed {}: {:?}", self.what, self.record)
    }
}

impl std::error::Error for ParseError {}

impl ParseError {
    pub(crate) fn new(what: &'static str, record: &[u8]) -> Self {
        Self {
            what,
            record: String::from_utf8_lossy(record).into_owned(),
        }
    }
}
