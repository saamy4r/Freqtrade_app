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
pub fn Loading(#[props(default)] kind: Skeleton) -> Element {
    rsx! {
        div { class: "skeleton", role: "status", "aria-label": "Loading",
            match kind {
                Skeleton::Trades => rsx! {
                    Hero {
                        Bone { w: "38%", h: 12, on_brand: true }
                        Bone { w: "62%", h: 34, on_brand: true }
                        Bone { w: "46%", h: 24, on_brand: true, round: true }
                        Bone { w: "100%", h: 8, on_brand: true, round: true }
                    }
                    div { class: "section__head", Bone { w: "34%", h: 18 } }
                    RowBones { count: 5 }
                },
                Skeleton::Stats => rsx! {
                    Hero {
                        Bone { w: "34%", h: 12, on_brand: true }
                        Bone { w: "56%", h: 34, on_brand: true }
                        Bone { w: "100%", h: 92, on_brand: true }
                    }
                    div { class: "tiles",
                        for i in 0..4 {
                            div { key: "{i}", class: "tile",
                                Bone { w: "48%", h: 11 }
                                Bone { w: "70%", h: 22 }
                            }
                        }
                    }
                },
                Skeleton::Plot => rsx! {
                    div { class: "sk-plot",
                        // A sketch of a price line, so the empty card already
                        // reads as a chart.
                        svg { class: "sk-plot__line", view_box: "0 0 300 120", preserve_aspect_ratio: "none",
                            path {
                                d: "M0 84 C20 80 30 60 50 64 S80 92 100 78 S130 40 150 46 S180 70 200 58 S240 22 260 30 S290 44 300 38",
                                vector_effect: "non-scaling-stroke",
                            }
                        }
                    }
                },
                Skeleton::Lines => rsx! {
                    div { class: "card sk-lines",
                        for (i, w) in ["86%", "64%", "92%", "48%", "78%", "70%", "88%", "56%", "74%"].into_iter().enumerate() {
                            Bone { key: "{i}", w, h: 10 }
                        }
                    }
                },
            }
            span { class: "sr-only", "Loading" }
        }
    }
}

/// Which screen a loading skeleton stands in for. Each one mirrors the real
/// layout, so content arrives where its outline already was.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Skeleton {
    /// A hero card over a list of rows: Open, Closed, Bots.
    #[default]
    Trades,
    /// A hero with a chart, over a grid of tiles.
    Stats,
    /// The plot area inside the chart card.
    Plot,
    /// Lines of text, for the log.
    Lines,
}

/// One placeholder shape.
#[component]
fn Bone(
    w: &'static str,
    h: u32,
    #[props(default)] on_brand: bool,
    #[props(default)] round: bool,
) -> Element {
    let class = match (on_brand, round) {
        (true, true) => "sk sk--on-brand sk--round",
        (true, false) => "sk sk--on-brand",
        (false, true) => "sk sk--round",
        (false, false) => "sk",
    };
    rsx! { span { class, style: "width:{w};height:{h}px", "aria-hidden": "true" } }
}

/// Placeholder trade rows in a list card.
#[component]
fn RowBones(count: usize) -> Element {
    const TITLES: [&str; 5] = ["30%", "38%", "26%", "34%", "28%"];
    const SUBS: [&str; 5] = ["56%", "48%", "60%", "52%", "44%"];
    rsx! {
        div { class: "card card--list",
            for i in 0..count {
                div { key: "{i}", class: "row sk-row",
                    span { class: "sk sk--circle", "aria-hidden": "true" }
                    div { class: "sk-row__main",
                        Bone { w: TITLES[i % 5], h: 14 }
                        Bone { w: SUBS[i % 5], h: 10 }
                    }
                    div { class: "sk-row__end",
                        Bone { w: "54px", h: 14 }
                        Bone { w: "44px", h: 16, round: true }
                    }
                }
            }
        }
    }
}
