//! Floating bottom navigation: five screens. Bots is reached from the header.

use dioxus::prelude::*;

use crate::app::Route;
use crate::components::icons::{Ic, Icon};

#[component]
pub fn BottomNav() -> Element {
    let current: Route = use_route();

    let tabs = [
        (Ic::Pulse, "Open", Route::OpenTrades {}),
        (Ic::CheckCircle, "Closed", Route::ClosedTrades {}),
        (Ic::Bars, "Stats", Route::Dashboard {}),
        (Ic::Candles, "Chart", Route::Chart {}),
        (Ic::Lines, "Logs", Route::Logs {}),
    ];

    rsx! {
        nav { class: "nav",
            for (icon, label, route) in tabs {
                {
                    let active = std::mem::discriminant(&current) == std::mem::discriminant(&route);
                    rsx! {
                        Link {
                            key: "{label}",
                            class: if active { "nav__item nav__item--active" } else { "nav__item" },
                            to: route,
                            Icon { icon, size: if active { 19 } else { 20 }, stroke: if active { 1.9 } else { 1.8 } }
                            if active {
                                span { class: "nav__label", "{label}" }
                            } else {
                                span { class: "sr-only", "{label}" }
                            }
                        }
                    }
                }
            }
        }
    }
}
