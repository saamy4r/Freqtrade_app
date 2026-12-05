//! Small shared building blocks of the design: the hero card, coin monograms,
//! side chips and profit figures.

use dioxus::prelude::*;

use crate::format::{self, Tone};

/// The one contour shape the hero decoration repeats at seven scales.
const BLOB: &str = "M0 -60 C45 -58 78 -30 74 6 C70 44 38 66 -4 62 C-48 58 -80 30 -74 -6 C-68 -44 -42 -62 0 -60Z";
const SCALES: [f64; 7] = [0.45, 0.8, 1.15, 1.5, 1.85, 2.2, 2.55];

/// Pine card at the top of a screen, with faint topographic lines behind it.
///
/// `right` and `top` place the contour centre relative to the card's top-right
/// corner, so the decoration sits in the same spot on any screen width.
#[component]
pub fn Hero(
    #[props(default = 50.0)] right: f64,
    #[props(default = 40.0)] top: f64,
    #[props(default)] class: String,
    children: Element,
) -> Element {
    // A fixed box anchored to the right edge; the group is centred inside it.
    let size = 340.0;
    let cx = size - right;
    rsx! {
        section { class: "hero {class}",
            svg {
                class: "hero__contour",
                width: "{size}",
                height: "{size}",
                "aria-hidden": "true",
                g {
                    transform: "translate({cx} {top}) rotate(-12)",
                    fill: "none",
                    stroke: "currentColor",
                    stroke_width: "1.2",
                    for scale in SCALES {
                        path {
                            d: BLOB,
                            transform: "scale({scale})",
                            vector_effect: "non-scaling-stroke",
                        }
                    }
                }
            }
            {children}
        }
    }
}

/// A large figure with its unit beside it, e.g. `1,267.33 USDT`.
#[component]
pub fn HeroFigure(
    value: String,
    unit: String,
    #[props(default)] tone: String,
    #[props(default)] small: bool,
) -> Element {
    rsx! {
        div { class: "hero__figure",
            span { class: if small { "hero__number hero__number--small {tone}" } else { "hero__number {tone}" }, "{value}" }
            if !unit.is_empty() {
                span { class: "hero__unit", "{unit}" }
            }
        }
    }
}

/// Coin monogram: two letters on a tint picked from the symbol.
#[component]
pub fn Monogram(symbol: String, #[props(default = 40)] size: u32) -> Element {
    let letters = format::monogram(&symbol);
    let tint = format::tint_index(&symbol, 8);
    rsx! {
        span {
            class: "mono tint-{tint}",
            style: "width:{size}px;height:{size}px",
            "aria-hidden": "true",
            span { class: "mono__text", "{letters}" }
        }
    }
}

/// Neutral outlined chip, used for the side of a trade. Side is never coloured
/// by profit or loss: that colour means outcome and nothing else.
#[component]
pub fn Chip(label: String, #[props(default)] accent: bool) -> Element {
    rsx! {
        span { class: if accent { "chip chip--accent" } else { "chip" }, "{label}" }
    }
}

/// The right-hand figures of a trade row: absolute P/L over a percent pill.
#[component]
pub fn PlFigures(abs: f64, ratio: f64) -> Element {
    let tone = Tone::of(ratio).class();
    rsx! {
        div { class: "pl",
            span { class: "pl__abs tone-{tone}", "{format::signed(abs, 2)}" }
            span { class: "pill pill--{tone}", "{format::percent(ratio)}" }
        }
    }
}

/// A centred spinner for a screen that has nothing to show yet.
#[component]
pub fn Loading() -> Element {
    rsx! { div { class: "empty", span { class: "spinner" } } }
}
