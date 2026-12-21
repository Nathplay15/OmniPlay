//! Save-game sync between PC and handheld through the user's NAS.
//!
//! Pure planning logic: snapshots describe save folders, the planner
//! decides upload/download/conflict per file, history entries make
//! rollback possible. Transport (SMB/NFS/Syncthing folder on the NAS)
//! and file copying are the shell's job; nothing goes to a cloud.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveFile {
    pub relative_path: String,
    pub size_bytes: u64,
    /// Content fingerprint (see `fingerprint`); equality is what matters.
    pub fingerprint: u64,
    pub modified_unix: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveSnapshot {
    pub game_id: String,
    pub device: String,
    pub taken_unix: i64,
    pub files: Vec<SaveFile>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncAction {
    Upload(String),
    Download(String),
    /// Both sides changed since the last common snapshot: the user
    /// picks, OmniPlay never silently overwrites a save.
    Conflict(String),
    DeleteRemote(String),
    DeleteLocal(String),
}

/// FNV-1a fingerprint: cheap change detection, not a security hash.
pub fn fingerprint(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Plan a two-way sync. `base` is the last snapshot both devices
/// agreed on (empty on first sync); it is what lets us tell "changed
/// here" from "changed on both sides".
pub fn plan_sync(
    base: &SaveSnapshot,
    local: &SaveSnapshot,
    remote: &SaveSnapshot,
) -> Vec<SyncAction> {
    fn find<'a>(snap: &'a SaveSnapshot, path: &str) -> Option<&'a SaveFile> {
        snap.files.iter().find(|f| f.relative_path == path)
    }
    let mut paths: Vec<&str> = Vec::new();
    for snap in [base, local, remote] {
        for f in &snap.files {
            if !paths.contains(&f.relative_path.as_str()) {
                paths.push(&f.relative_path);
            }
        }
    }
    paths.sort_unstable();
    let mut actions = Vec::new();
    for path in paths {
        let (b, l, r) = (find(base, path), find(local, path), find(remote, path));
        let same = |a: Option<&SaveFile>, c: Option<&SaveFile>| {
            a.map(|f| f.fingerprint) == c.map(|f| f.fingerprint)
        };
        if same(l, r) {
            continue;
        }
        let local_changed = !same(b, l);
        let remote_changed = !same(b, r);
        actions.push(match (local_changed, remote_changed, l, r) {
            (true, true, _, _) => SyncAction::Conflict(path.to_string()),
            (true, false, Some(_), _) => SyncAction::Upload(path.to_string()),
            (true, false, None, _) => SyncAction::DeleteRemote(path.to_string()),
            (false, true, _, Some(_)) => SyncAction::Download(path.to_string()),
            (false, true, _, None) => SyncAction::DeleteLocal(path.to_string()),
            _ => continue,
        });
    }
    actions
}

/// One entry of the per-game save history kept on the NAS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub snapshot: SaveSnapshot,
    pub label: String,
}

/// Pick the snapshot to roll back to: the newest entry strictly
/// older than `before_unix`, so "undo the last sync" is one call.
pub fn rollback_target(history: &[HistoryEntry], before_unix: i64) -> Option<&HistoryEntry> {
    history
        .iter()
        .filter(|e| e.snapshot.taken_unix < before_unix)
        .max_by_key(|e| e.snapshot.taken_unix)
}

/// Retention: keep the newest `keep` entries, always keep the oldest
/// one too (the "before everything" escape hatch).
pub fn prune_history(history: &mut Vec<HistoryEntry>, keep: usize) {
    if history.len() <= keep.max(1) {
        return;
    }
    history.sort_by_key(|e| e.snapshot.taken_unix);
    let excess = history.len() - keep.max(1);
    history.drain(1..=excess);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(files: &[(&str, u64)]) -> SaveSnapshot {
        SaveSnapshot {
            game_id: "steam:1".into(),
            device: "pc".into(),
            taken_unix: 0,
            files: files
                .iter()
                .map(|(p, fp)| SaveFile {
                    relative_path: p.to_string(),
                    size_bytes: 10,
                    fingerprint: *fp,
                    modified_unix: 0,
                })
                .collect(),
        }
    }

    #[test]
    fn upload_download_and_conflict() {
        let base = snap(&[("a.sav", 1), ("b.sav", 1), ("c.sav", 1)]);
        let local = snap(&[("a.sav", 2), ("b.sav", 1), ("c.sav", 2)]);
        let remote = snap(&[("a.sav", 1), ("b.sav", 2), ("c.sav", 3)]);
        let actions = plan_sync(&base, &local, &remote);
        assert_eq!(
            actions,
            vec![
                SyncAction::Upload("a.sav".into()),
                SyncAction::Download("b.sav".into()),
                SyncAction::Conflict("c.sav".into()),
            ]
        );
    }

    #[test]
    fn rollback_and_prune() {
        let mut history: Vec<HistoryEntry> = (0..5)
            .map(|i| HistoryEntry {
                snapshot: SaveSnapshot {
                    taken_unix: i * 100,
                    ..snap(&[])
                },
                label: format!("sync {i}"),
            })
            .collect();
        assert_eq!(rollback_target(&history, 400).unwrap().label, "sync 3");
        prune_history(&mut history, 2);
        let labels: Vec<&str> = history.iter().map(|e| e.label.as_str()).collect();
        assert_eq!(labels, vec!["sync 0", "sync 4"]);
    }
}
