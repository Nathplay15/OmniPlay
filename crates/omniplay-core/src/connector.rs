//! Connector trait: one implementation per store or source.

use crate::model::{Game, Store};
use std::fmt;

#[derive(Debug)]
pub enum ConnectorError {
    /// The store client or its data was not found on this machine.
    NotFound(String),
    Io(std::io::Error),
    Parse(String),
    /// The operation needs an account session this prototype does not
    /// implement yet (login flows land per store, see docs/roadmap.md).
    NotImplemented(&'static str),
}

impl fmt::Display for ConnectorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConnectorError::NotFound(what) => write!(f, "not found: {what}"),
            ConnectorError::Io(e) => write!(f, "io error: {e}"),
            ConnectorError::Parse(what) => write!(f, "parse error: {what}"),
            ConnectorError::NotImplemented(what) => write!(f, "not implemented yet: {what}"),
        }
    }
}

impl std::error::Error for ConnectorError {}

impl From<std::io::Error> for ConnectorError {
    fn from(e: std::io::Error) -> Self {
        ConnectorError::Io(e)
    }
}

pub type ConnectorResult<T> = Result<T, ConnectorError>;

/// A source of games for the unified library.
///
/// Implementations must be honest about their depth: full connectors
/// (Steam local scan, Epic/GOG/Amazon through their free backend tools,
/// itch.io, manual entries) versus detect-only stores (EA, Ubisoft,
/// Xbox, Battle.net), which only report locally installed games.
pub trait Connector {
    fn store(&self) -> Store;

    /// Scan this source and return the games it knows about.
    fn scan(&self) -> ConnectorResult<Vec<Game>>;
}
