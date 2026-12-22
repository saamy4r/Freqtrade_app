//! Floating bottom navigation: five screens. Bots is reached from the header.
//!
//! The bar lives in the shell layout, not in any screen, so it is never
//! redrawn on a tab switch. One cream pill sits behind the items and slides to
//! the selected one; the items stay in the DOM with stable keys so their width
//! and label can animate instead of being swapped out.

use dioxus::prelude::*;

use crate::app::Route;
use crate::components::icons::{Ic, Icon};

/// The tabs, in bar order.
pub const TABS: [(Ic, &str); 5] = [
    (Ic::Pulse, "Open"),
    (Ic::CheckCircle, "Closed"),
    (Ic::Bars, "Stats"),
    (Ic::Candles, "Chart"),
    (Ic::Lines, "Logs"),
];

/// The route a tab opens.
pub fn tab_route(index: usize) -> Route {
    match index {
        0 => Route::OpenTrades {},
        1 => Route::ClosedTrades {},
        2 => Route::Dashboard {},
        3 => Route::Chart {},
        _ => Route::Logs {},
    }
}

/// The tab a route belongs to; `None` for screens outside the bar.
pub fn tab_index(route: &Route) -> Option<usize> {
    match route {
        Route::OpenTrades {} => Some(0),
        Route::ClosedTrades {} => Some(1),
        Route::Dashboard {} => Some(2),
        Route::Chart {} => Some(3),
        Route::Logs {} => Some(4),
        Route::Bots {} => None,
    }
}

#[component]
pub fn BottomNav() -> Element {
    let route: Route = use_route();
    let selected = tab_index(&route).unwrap_or(0);

    rsx! {
        nav { class: "nav", role: "tablist", style: "--i: {selected}",
            span { class: "nav__pill", "aria-hidden": "true" }
            for (index, (icon, label)) in TABS.into_iter().enumerate() {
                {
                    let active = index == selected;
                    rsx! {
                        button {
                            key: "{label}",
                            r#type: "button",
                            role: "tab",
                            class: if active { "nav__item nav__item--active" } else { "nav__item" },
                            "aria-label": label,
                            "aria-selected": if active { "true" } else { "false" },
                            onclick: move |_| {
                                if index == selected {
                                    return;
                                }
                                navigator().push(tab_route(index));
                            },
                            Icon { icon, size: 20, stroke: 1.85 }
                            span { class: "nav__label", "aria-hidden": "true", "{label}" }
                        }
                    }
                }
            }
        }
    }
}
