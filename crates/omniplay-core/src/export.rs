//! Shareable library page export and release reminders.
//!
//! Export produces one self-contained HTML file the user can share
//! anywhere (no OmniPlay account, no tracking). Reminders watch
//! wishlist release dates and free-game deadlines locally.

use crate::model::{Game, Library};

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A single-file HTML page listing the library, grouped by store.
pub fn library_page_html(library: &Library, owner_name: &str) -> String {
    let mut html = String::from(
        "<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
         <title>Game library</title><style>body{font-family:system-ui;\
         background:#10121c;color:#f2f3f7;margin:2rem}li{margin:.25rem 0}\
         .store{opacity:.6;font-size:.85em}</style></head><body>\n",
    );
    html.push_str(&format!(
        "<h1>{}'s library ({} games)</h1>\n<ul>\n",
        escape_html(owner_name),
        library.games.len()
    ));
    for game in &library.games {
        html.push_str(&format!(
            "<li>{} <span class=\"store\">{}</span></li>\n",
            escape_html(&game.title),
            game.store.label()
        ));
    }
    html.push_str("</ul>\n<p>Exported from OmniPlay.</p>\n</body></html>\n");
    html
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseReminder {
    pub title: String,
    pub release_unix: i64,
    /// Days before release to remind.
    pub remind_days_before: i64,
}

impl ReleaseReminder {
    pub fn is_due(&self, now_unix: i64) -> bool {
        let remind_at = self.release_unix - self.remind_days_before * 86_400;
        now_unix >= remind_at && now_unix < self.release_unix + 86_400
    }

    pub fn released(&self, now_unix: i64) -> bool {
        now_unix >= self.release_unix
    }
}

pub fn due_reminders(reminders: &[ReleaseReminder], now_unix: i64) -> Vec<&ReleaseReminder> {
    reminders.iter().filter(|r| r.is_due(now_unix)).collect()
}

/// Games in the library with no cover yet (export/UI polish list).
pub fn missing_covers(library: &Library) -> Vec<&Game> {
    library.games.iter().filter(|g| g.cover.is_none()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Store;

    #[test]
    fn export_escapes_and_lists() {
        let mut library = Library::default();
        library.merge([Game::new(Store::Steam, "1", "A <B> & C")]);
        let html = library_page_html(&library, "Alex");
        assert!(html.contains("A &lt;B&gt; &amp; C"));
        assert!(html.contains("1 games"));
        assert_eq!(missing_covers(&library).len(), 1);
    }

    #[test]
    fn reminder_window() {
        let reminder = ReleaseReminder {
            title: "Hades II".into(),
            release_unix: 10 * 86_400,
            remind_days_before: 1,
        };
        assert!(!reminder.is_due(8 * 86_400));
        assert!(reminder.is_due(9 * 86_400 + 100));
        assert!(reminder.released(10 * 86_400));
        assert!(!reminder.is_due(12 * 86_400));
    }
}
