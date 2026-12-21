//! Full store connectors backed by existing free tools, run as
//! separate processes: Legendary (Epic), gogdl (GOG), Nile (Amazon).
//! These are the same backends Heroic Games Launcher uses; OmniPlay
//! calls them as external programs and never copies their code, which
//! keeps licensing clean (see README, "Licensing").
//!
//! This prototype detects the tools and describes the integration;
//! account login flows and library sync per store are roadmap items
//! (docs/roadmap.md), so `scan` reports NotImplemented instead of
//! pretending to return a library.

use crate::connector::{Connector, ConnectorError, ConnectorResult};
use crate::model::{Game, Store};
use std::path::PathBuf;

pub struct BackendConnector {
    pub store: Store,
    /// Backend executable name, e.g. "legendary", "gogdl", "nile".
    pub tool: &'static str,
    /// Upstream project, credited in the UI and docs.
    pub upstream: &'static str,
}

impl BackendConnector {
    pub fn epic() -> Self {
        BackendConnector {
            store: Store::Epic,
            tool: "legendary",
            upstream: "https://github.com/derrod/legendary",
        }
    }

    pub fn gog() -> Self {
        BackendConnector {
            store: Store::Gog,
            tool: "gogdl",
            upstream: "https://github.com/Heroic-Games-Launcher/heroic-gogdl",
        }
    }

    pub fn amazon() -> Self {
        BackendConnector {
            store: Store::Amazon,
            tool: "nile",
            upstream: "https://github.com/imLinguin/nile",
        }
    }

    /// Locate the backend tool on PATH or in OmniPlay's tools folder.
    pub fn tool_path(&self) -> Option<PathBuf> {
        if let Some(paths) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&paths) {
                let candidate = dir.join(self.tool);
                if candidate.exists() {
                    return Some(candidate);
                }
                let exe = dir.join(format!("{}.exe", self.tool));
                if exe.exists() {
                    return Some(exe);
                }
            }
        }
        None
    }
}

impl Connector for BackendConnector {
    fn store(&self) -> Store {
        self.store
    }

    fn scan(&self) -> ConnectorResult<Vec<Game>> {
        if self.tool_path().is_none() {
            return Err(ConnectorError::NotFound(format!(
                "{} backend tool ({}) is not installed yet",
                self.store.label(),
                self.tool
            )));
        }
        Err(ConnectorError::NotImplemented(
            "store login and library sync land per store; see docs/roadmap.md",
        ))
    }
}

/// itch.io has an official desktop app and a documented API; the
/// connector will read the app's local library database. Prototype
/// status: detection only.
pub struct ItchConnector;

impl Connector for ItchConnector {
    fn store(&self) -> Store {
        Store::Itch
    }

    fn scan(&self) -> ConnectorResult<Vec<Game>> {
        Err(ConnectorError::NotImplemented(
            "itch.io library import is a roadmap item; see docs/roadmap.md",
        ))
    }
}
