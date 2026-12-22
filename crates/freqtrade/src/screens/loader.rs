//! Shared helpers for screens that load one aggregated payload.

use dioxus::prelude::*;
use time::OffsetDateTime;

use crate::app::{PaneTab, SelectedTab};
use crate::format;
use crate::state::App;

/// The current time in epoch milliseconds.
///
/// Deliberately not `OffsetDateTime::now_utc()`: on `wasm32-unknown-unknown`
/// the `time` crate has no clock unless its `wasm-bindgen` feature is enabled,
/// and calling it **panics**. That panic aborted the render part-way through,
/// so the screen kept whatever it had shown before — a spinner that never
/// resolved, with no console error and a perfectly healthy network response.
/// It only ever fired on the offline path, because that is the only branch
/// that asks what time it is.
#[cfg(target_arch = "wasm32")]
pub fn now_millis() -> i64 {
    js_sys::Date::now() as i64
}

#[cfg(not(target_arch = "wasm32"))]
pub fn now_millis() -> i64 {
    (OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000) as i64
}

/// Calls `refresh` whenever the user pulls the screen down to refresh.
///
/// Only a change after mount counts: the effect also runs once when the
/// screen appears, and that must not force a refetch the screen's own
/// resource is already making. Tab screens stay mounted while hidden, so a
/// pull only refreshes the one in view.
pub fn use_pull_refresh(mut refresh: impl FnMut() + 'static) {
    let pull = App::get().pull;
    let selected = use_hook(try_consume_context::<SelectedTab>);
    let pane = use_hook(try_consume_context::<PaneTab>);
    let mut seen = use_signal(|| *pull.peek());
    use_effect(move || {
        let now = pull();
        if now != *seen.peek() {
            seen.set(now);
            let in_view = match (selected, pane) {
                (Some(SelectedTab(tab)), Some(PaneTab(mine))) => *tab.peek() == mine,
                _ => true,
            };
            if in_view {
                refresh();
            }
        }
    });
}

/// Formats a sync time for the offline banner, e.g. "3m ago".
pub fn synced_label(at: Option<OffsetDateTime>) -> Option<String> {
    let now = now_millis();
    at.map(|t| {
        let then = (t.unix_timestamp_nanos() / 1_000_000) as i64;
        format::ago(((now - then) / 1000).max(0))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recent_sync_reads_as_just_now() {
        let now = OffsetDateTime::from_unix_timestamp(now_millis() / 1000).unwrap();
        assert_eq!(synced_label(Some(now)).as_deref(), Some("just now"));
        assert_eq!(synced_label(None), None);
    }

    #[test]
    fn an_older_sync_reads_in_minutes() {
        let then = OffsetDateTime::from_unix_timestamp(now_millis() / 1000 - 600).unwrap();
        assert_eq!(synced_label(Some(then)).as_deref(), Some("10m ago"));
    }
}
