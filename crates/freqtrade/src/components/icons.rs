//! Line icons, drawn inline so they follow `currentColor` and need no assets.
//!
//! Lucide-style: a 24-unit grid, round caps and joins, a 1.75–2px stroke.

use dioxus::prelude::*;

/// Every icon the app draws.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ic {
    Robot,
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    ChevronUp,
    Moon,
    Sun,
    ArrowUpRight,
    ArrowDownRight,
    ArrowRight,
    ArrowDown,
    Pulse,
    CheckCircle,
    Bars,
    Candles,
    Lines,
    Trophy,
    Check,
    Plus,
    Trash,
    WifiOff,
    Key,
    Alert,
    Search,
    Inbox,
    Pause,
    Refresh,
}

#[component]
pub fn Icon(
    icon: Ic,
    #[props(default = 20)] size: u32,
    #[props(default = 1.8)] stroke: f64,
) -> Element {
    rsx! {
        svg {
            class: "icon",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "{stroke}",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            {shape(icon)}
        }
    }
}

fn shape(icon: Ic) -> Element {
    match icon {
        Ic::Robot => rsx! {
            rect { x: "4", y: "7", width: "16", height: "12", rx: "3" }
            path { d: "M12 3v4M9 12h.01M15 12h.01M9.5 15.5h5" }
        },
        Ic::ChevronDown => rsx! { path { d: "m6 9 6 6 6-6" } },
        Ic::ChevronUp => rsx! { path { d: "m18 15-6-6-6 6" } },
        Ic::ChevronLeft => rsx! { path { d: "m15 18-6-6 6-6" } },
        Ic::ChevronRight => rsx! { path { d: "m9 18 6-6-6-6" } },
        Ic::Moon => rsx! { path { d: "M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z" } },
        Ic::Sun => rsx! {
            circle { cx: "12", cy: "12", r: "4" }
            path { d: "M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41" }
        },
        Ic::ArrowUpRight => rsx! { path { d: "M7 17 17 7M9 7h8v8" } },
        Ic::ArrowDownRight => rsx! { path { d: "M7 7l10 10M17 9v8H9" } },
        Ic::ArrowRight => rsx! { path { d: "M5 12h14M13 6l6 6-6 6" } },
        Ic::ArrowDown => rsx! { path { d: "M12 5v14M6 13l6 6 6-6" } },
        Ic::Pulse => rsx! { path { d: "M3 12h4l3-8 4 16 3-8h4" } },
        Ic::CheckCircle => rsx! {
            circle { cx: "12", cy: "12", r: "9" }
            path { d: "m8.5 12 2.5 2.5 4.5-5" }
        },
        Ic::Bars => rsx! { path { d: "M4 20V10M10 20V4M16 20v-7M22 20H2" } },
        Ic::Candles => rsx! {
            path { d: "M7 3v4M7 15v6M17 3v8M17 19v2" }
            rect { x: "4.5", y: "7", width: "5", height: "8", rx: "1" }
            rect { x: "14.5", y: "11", width: "5", height: "8", rx: "1" }
        },
        Ic::Lines => rsx! { path { d: "M4 6h16M4 12h10M4 18h13" } },
        Ic::Trophy => rsx! {
            path { d: "M8 21h8M12 17v4M7 4h10v5a5 5 0 0 1-10 0V4zM17 6h3a3 3 0 0 1-3 3M7 6H4a3 3 0 0 0 3 3" }
        },
        Ic::Check => rsx! { path { d: "m5 12 5 5 9-10" } },
        Ic::Plus => rsx! { path { d: "M12 5v14M5 12h14" } },
        Ic::Trash => rsx! {
            path { d: "M4 7h16M10 11v6M14 11v6M6 7l1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12M9 7V4h6v3" }
        },
        Ic::WifiOff => rsx! {
            path { d: "M2 2l20 20M8.5 16.5a5 5 0 0 1 7 0M5 12.9a10 10 0 0 1 5.2-2.8M19 12.9a10 10 0 0 0-2.3-1.6M2 8.8a15 15 0 0 1 4.2-2.6M22 8.8A15 15 0 0 0 10.7 5M12 20h.01" }
        },
        Ic::Key => rsx! {
            circle { cx: "7.5", cy: "15.5", r: "4.5" }
            path { d: "M10.7 12.3 21 2M17 6l3 3M14 9l2 2" }
        },
        Ic::Alert => rsx! {
            path { d: "M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z" }
            path { d: "M12 9v4M12 17h.01" }
        },
        Ic::Search => rsx! {
            circle { cx: "11", cy: "11", r: "7" }
            path { d: "m20 20-3.5-3.5" }
        },
        Ic::Inbox => rsx! {
            path { d: "M22 12h-6l-2 3h-4l-2-3H2" }
            path { d: "M5.5 5.1 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.5-6.9A2 2 0 0 0 16.8 4H7.2a2 2 0 0 0-1.7 1.1z" }
        },
        Ic::Pause => rsx! {
            circle { cx: "12", cy: "12", r: "9" }
            path { d: "M10 9v6M14 9v6" }
        },
        Ic::Refresh => rsx! {
            path { d: "M21 12a9 9 0 0 1-15.4 6.4L3 16M3 12a9 9 0 0 1 15.4-6.4L21 8M21 3v5h-5M3 21v-5h5" }
        },
    }
}
