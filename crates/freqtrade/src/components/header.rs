//! Top bar: a pill naming the active bot (tap to switch bots) and the theme
//! toggle.

use dioxus::prelude::*;

use crate::api;
use crate::app::Route;
use crate::components::icons::{Ic, Icon};
use crate::format;
use crate::screens::loader::{now_millis, synced_label};
use crate::state::{App, Theme};

/// What the subtitle under the bot's name says.
#[derive(Clone, PartialEq)]
enum Status {
    /// No bot selected yet, so there is nothing to report.
    None,
    Connecting,
    /// Reachable. `dry` is the bot's mode; `at` is when we last heard from it.
    Online { dry: bool, at: i64 },
    /// Served from cache. `ago` is how stale.
    Offline { ago: Option<String> },
}

#[component]
pub fn Header() -> Element {
    let mut app = App::get();
    let active = app.active;

    // Re-runs whenever the active bot changes, and on every server push, so
    // the status and the "live HH:MM" time follow the bot in and out of reach.
    //
    // Signals are read in the closure body, NOT inside the async block.
    // Reading them inside the future makes the resource subscribe to something
    // that changes as a result of its own completion, so it restarts forever.
    let revision = app.revision;
    let config = use_resource(move || {
        let id = active.read().clone();
        let _ = revision.read();
        async move {
            let id = id?;
            let result = api::config(&id, false).await;
            Some((result, now_millis()))
        }
    });

    let status = match &*config.read_unchecked() {
        None => Status::Connecting,
        Some(None) => Status::None,
        Some(Some((Ok(envelope), _))) if envelope.stale => Status::Offline {
            ago: synced_label(envelope.last_synced),
        },
        Some(Some((Ok(envelope), at))) => Status::Online {
            dry: envelope.data.dry_run,
            at: *at,
        },
        Some(Some((Err(_), _))) => Status::Offline { ago: None },
    };

    let name = app
        .active_bot()
        .map(|b| b.name)
        .unwrap_or_else(|| "Freqtrade".to_owned());
    let theme = *app.theme.read();
    let dot = match status {
        Status::Online { .. } => "status-dot status-dot--on",
        Status::Offline { .. } => "status-dot status-dot--off",
        _ => "status-dot",
    };

    rsx! {
        header { class: "header",
            button {
                class: "switcher",
                "aria-label": "Switch bot, current {name}",
                onclick: move |_| { navigator().push(Route::Bots {}); },
                span { class: "switcher__avatar",
                    Icon { icon: Ic::Robot, size: 18, stroke: 1.8 }
                    span { class: "{dot}" }
                }
                span { class: "switcher__text",
                    span { class: "switcher__name", "{name}" }
                    span { class: "switcher__sub",
                        match status {
                            Status::None => rsx! { "No bot selected" },
                            Status::Connecting => rsx! { "Connecting…" },
                            Status::Online { dry, at } => rsx! {
                                if dry { "Dry run" } else { "Live trading" }
                                " · live {format::clock_short(at)}"
                            },
                            Status::Offline { ago: Some(ago) } => rsx! { "Offline · synced {ago}" },
                            Status::Offline { ago: None } => rsx! { "Offline" },
                        }
                    }
                }
                span { class: "switcher__chevron", Icon { icon: Ic::ChevronDown, size: 16, stroke: 2.0 } }
            }
            button {
                class: "round-btn",
                "aria-label": if theme == Theme::Dark { "Switch to light theme" } else { "Switch to dark theme" },
                onclick: move |_| app.toggle_theme(),
                if theme == Theme::Dark {
                    Icon { icon: Ic::Sun, size: 20, stroke: 1.75 }
                } else {
                    Icon { icon: Ic::Moon, size: 20, stroke: 1.75 }
                }
            }
        }
    }
}
