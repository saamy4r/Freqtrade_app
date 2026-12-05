//! Display formatting.
//!
//! Centralised so a profit is coloured and signed the same way on every screen.
//! The Flutter version repeated `toStringAsFixed` and colour logic per widget,
//! which is how the Dashboard and Open Trades ended up disagreeing about how
//! many decimals a profit has.
//!
//! Numbers carry thousands separators (`1,267.33`) and negatives use a real
//! minus sign (`−`, U+2212), which is the same width as the digits in a
//! tabular font and so keeps columns aligned where a hyphen would not.

/// The typographic minus sign.
pub const MINUS: char = '\u{2212}';

/// Whether a number should read as a gain, a loss, or neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Profit,
    Loss,
    Flat,
}

impl Tone {
    pub fn of(value: f64) -> Self {
        if value > 0.0 {
            Self::Profit
        } else if value < 0.0 {
            Self::Loss
        } else {
            Self::Flat
        }
    }

    /// CSS modifier suffix, e.g. `tone--profit`.
    pub fn class(self) -> &'static str {
        match self {
            Self::Profit => "profit",
            Self::Loss => "loss",
            Self::Flat => "flat",
        }
    }
}

/// `value` with `decimals` places, thousands separators and a real minus.
pub fn number(value: f64, decimals: usize) -> String {
    let raw = format!("{:.*}", decimals, value.abs());
    let (int, frac) = match raw.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (raw.as_str(), None),
    };
    let mut grouped = String::with_capacity(raw.len() + raw.len() / 3 + 1);
    for (i, digit) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    if let Some(frac) = frac {
        grouped.push('.');
        grouped.push_str(frac);
    }
    // A value that rounds to zero is not negative, whatever its sign bit says.
    let is_zero = raw.chars().all(|c| c == '0' || c == '.');
    if value < 0.0 && !is_zero {
        format!("{MINUS}{grouped}")
    } else {
        grouped
    }
}

/// Like [`number`], with a `+` in front of a gain.
pub fn signed(value: f64, decimals: usize) -> String {
    let body = number(value, decimals);
    if value > 0.0 && body.chars().any(|c| c.is_ascii_digit() && c != '0') {
        format!("+{body}")
    } else {
        body
    }
}

/// An amount with its currency, e.g. `1,198.90 USDT`.
pub fn money(value: f64, currency: &str) -> String {
    if currency.is_empty() {
        number(value, 2)
    } else {
        format!("{} {currency}", number(value, 2))
    }
}

/// An amount that is explicitly a gain or loss, so the sign is always shown.
pub fn signed_money(value: f64, currency: &str) -> String {
    if currency.is_empty() {
        signed(value, 2)
    } else {
        format!("{} {currency}", signed(value, 2))
    }
}

/// A ratio as a percentage, e.g. `0.0123` becomes `+1.23%`.
///
/// Freqtrade reports `profit_ratio` as a ratio, not a percentage; multiplying
/// in one place stops the factor-of-100 mistakes that scattering it invites.
pub fn percent(ratio: f64) -> String {
    format!("{}%", signed(ratio * 100.0, 2))
}

/// A ratio as an unsigned percentage, for quantities that have no direction —
/// a drawdown or a win rate is a magnitude, not a gain.
pub fn magnitude_percent(ratio: f64) -> String {
    format!("{}%", number(ratio.abs() * 100.0, 2))
}

/// A price, with enough decimals to be useful for cheap assets.
///
/// Five significant digits, never fewer than two decimals: a fixed two would
/// render SHIB as `0.00`, and a fixed eight pads ETH with noise.
pub fn price(value: f64) -> String {
    let magnitude = value.abs();
    if magnitude == 0.0 {
        return "0".to_owned();
    }
    let digits_before = magnitude.log10().floor() as i32 + 1;
    let decimals = (5 - digits_before).clamp(2, 10) as usize;
    number(value, decimals)
}

/// The first two letters of a symbol, for its monogram: `1000PEPE` is `PE`.
pub fn monogram(symbol: &str) -> String {
    let letters: String = symbol
        .chars()
        .skip_while(|c| !c.is_alphabetic())
        .take(2)
        .collect();
    if letters.is_empty() {
        symbol.chars().take(2).collect()
    } else {
        letters.to_uppercase()
    }
}

/// The base asset of a pair: `EUL/USDT:USDT` is `EUL`.
pub fn base_symbol(pair: &str) -> &str {
    pair.split(['/', ':']).next().unwrap_or(pair)
}

/// A stable small number for a name, to pick its tint. Not `DefaultHasher`,
/// whose output is allowed to change between Rust releases.
pub fn tint_index(name: &str, buckets: usize) -> usize {
    let mut hash: u32 = 2_166_136_261;
    for byte in name.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    (hash as usize) % buckets.max(1)
}

/// A span of time, e.g. `3d`, `1d 6h`, `5h 20m`, `45m`.
pub fn duration(seconds: i64) -> String {
    let seconds = seconds.max(0);
    let (d, h, m) = (seconds / 86_400, seconds % 86_400 / 3600, seconds % 3600 / 60);
    match (d, h, m) {
        (0, 0, m) => format!("{m}m"),
        (0, h, 0) => format!("{h}h"),
        (0, h, m) => format!("{h}h {m}m"),
        (d, 0, _) => format!("{d}d"),
        (d, h, _) => format!("{d}d {h}h"),
    }
}

/// Freqtrade's `avg_duration` (`"3 days, 13:12:45"`, `"0:45:00"`) as `3d 13h`.
///
/// Anything that does not parse is returned unchanged rather than hidden.
pub fn freqtrade_duration(raw: &str) -> String {
    let (days, clock) = match raw.split_once(',') {
        Some((d, rest)) => {
            let days = d.split_whitespace().next().and_then(|n| n.parse::<i64>().ok());
            (days, rest.trim())
        }
        None => (Some(0), raw.trim()),
    };
    let mut parts = clock.split(':').map(|p| p.split('.').next().unwrap_or(p).parse::<i64>());
    match (days, parts.next(), parts.next()) {
        (Some(d), Some(Ok(h)), Some(Ok(m))) => duration(d * 86_400 + h * 3600 + m * 60),
        _ => raw.to_owned(),
    }
}

const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September",
    "October", "November", "December",
];
const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// Calendar parts of an instant: (weekday from Sunday, day, month from 0,
/// hour, minute, second).
///
/// In the browser these are local time. Native builds have no reliable local
/// offset (the `time` crate refuses to read it from a multi-threaded process),
/// so they show UTC, as the app always has.
#[cfg(target_arch = "wasm32")]
fn parts(millis: i64) -> (usize, u32, usize, u32, u32, u32) {
    let d = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(millis as f64));
    (
        d.get_day() as usize,
        d.get_date(),
        d.get_month() as usize,
        d.get_hours(),
        d.get_minutes(),
        d.get_seconds(),
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn parts(millis: i64) -> (usize, u32, usize, u32, u32, u32) {
    use time::OffsetDateTime;
    let d = OffsetDateTime::from_unix_timestamp_nanos(millis as i128 * 1_000_000)
        .unwrap_or(OffsetDateTime::UNIX_EPOCH);
    (
        d.weekday().number_days_from_sunday() as usize,
        u32::from(d.day()),
        u8::from(d.month()) as usize - 1,
        u32::from(d.hour()),
        u32::from(d.minute()),
        u32::from(d.second()),
    )
}

/// Epoch milliseconds as a date and time: `2 Dec, 16:00`.
pub fn datetime(millis: i64) -> String {
    let (_, day, month, hour, minute, _) = parts(millis);
    format!("{day} {}, {hour:02}:{minute:02}", &MONTHS[month][..3])
}

/// Epoch milliseconds as a short date: `25 Nov`.
pub fn short_date(millis: i64) -> String {
    let (_, day, month, ..) = parts(millis);
    format!("{day} {}", &MONTHS[month][..3])
}

/// A day heading for a list grouped by date: `Thu, 4 December`.
pub fn day_heading(millis: i64) -> String {
    let (weekday, day, month, ..) = parts(millis);
    format!("{}, {day} {}", WEEKDAYS[weekday], MONTHS[month])
}

/// A range of dates: `25 Nov – 4 Dec`.
pub fn date_range(from: i64, to: i64) -> String {
    let (a, b) = (short_date(from), short_date(to));
    if a == b {
        a
    } else {
        format!("{a} – {b}")
    }
}

/// Epoch milliseconds as a 24-hour clock time, `14:30:05`.
///
/// Logs are read as a sequence of moments within a session, so the date is
/// noise; the legacy screen got this shape right by slicing characters 11..19
/// out of the timestamp string, which only worked while the format held.
pub fn clock(millis: i64) -> String {
    let (.., hour, minute, second) = parts(millis);
    format!("{hour:02}:{minute:02}:{second:02}")
}

/// Hours and minutes only, `14:30`.
pub fn clock_short(millis: i64) -> String {
    let (.., hour, minute, _) = parts(millis);
    format!("{hour:02}:{minute:02}")
}

/// How long ago, for the offline banner: "3m ago", "just now".
pub fn ago(seconds: i64) -> String {
    match seconds {
        s if s < 45 => "just now".to_owned(),
        s if s < 5400 => format!("{}m ago", (s as f64 / 60.0).round() as i64),
        s if s < 172_800 => format!("{}h ago", (s as f64 / 3600.0).round() as i64),
        s => format!("{}d ago", s / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentages_are_signed_and_scaled() {
        // Freqtrade sends a ratio; a missing x100 here is a whole class of bug.
        assert_eq!(percent(0.0123), "+1.23%");
        assert_eq!(percent(-0.05), "−5.00%");
        assert_eq!(percent(0.0), "0.00%");
    }

    #[test]
    fn money_carries_its_currency_and_separators() {
        assert_eq!(money(1198.9, "USDT"), "1,198.90 USDT");
        assert_eq!(money(1_234_567.891, ""), "1,234,567.89");
        assert_eq!(signed_money(6.16, "USDT"), "+6.16 USDT");
        assert_eq!(signed_money(-2.5, "USDT"), "−2.50 USDT");
        assert_eq!(money(5.0, ""), "5.00");
        assert_eq!(money(999.999, ""), "1,000.00");
    }

    #[test]
    fn a_value_that_rounds_to_zero_has_no_sign() {
        assert_eq!(signed(-0.001, 2), "0.00");
        assert_eq!(signed(0.001, 2), "0.00");
    }

    #[test]
    fn prices_keep_precision_for_cheap_assets() {
        // Two fixed decimals would render this as 0.00.
        assert_eq!(price(0.000012), "0.000012000");
        assert_eq!(price(0.35), "0.35000");
        assert_eq!(price(0.9807), "0.98070");
        assert_eq!(price(2500.5), "2,500.50");
        assert_eq!(price(863.81), "863.81");
        assert_eq!(price(1.12391), "1.1239");
        assert_eq!(price(-147.0), "−147.00");
        assert_eq!(price(0.0), "0");
    }

    #[test]
    fn magnitudes_carry_no_sign() {
        assert_eq!(magnitude_percent(0.0863), "8.63%");
        assert_eq!(magnitude_percent(-0.0863), "8.63%");
    }

    #[test]
    fn tone_follows_the_sign() {
        assert_eq!(Tone::of(1.0), Tone::Profit);
        assert_eq!(Tone::of(-1.0), Tone::Loss);
        assert_eq!(Tone::of(0.0), Tone::Flat);
        assert_eq!(Tone::of(1.0).class(), "profit");
    }

    #[test]
    fn monograms_skip_leading_digits() {
        assert_eq!(monogram("EUL"), "EU");
        assert_eq!(monogram("1000PEPE"), "PE");
        assert_eq!(monogram("1000"), "10");
        assert_eq!(base_symbol("EUL/USDT:USDT"), "EUL");
        assert_eq!(base_symbol("BTC"), "BTC");
    }

    #[test]
    fn tints_are_stable() {
        assert_eq!(tint_index("ETH", 8), tint_index("ETH", 8));
        assert!(tint_index("ETH", 8) < 8);
    }

    #[test]
    fn durations_read_naturally() {
        assert_eq!(duration(3 * 86_400), "3d");
        assert_eq!(duration(86_400 + 6 * 3600 + 120), "1d 6h");
        assert_eq!(duration(5 * 3600 + 20 * 60), "5h 20m");
        assert_eq!(duration(2 * 3600), "2h");
        assert_eq!(duration(45 * 60), "45m");
        assert_eq!(freqtrade_duration("3 days, 13:12:45"), "3d 13h");
        assert_eq!(freqtrade_duration("1 day, 0:05:00"), "1d");
        assert_eq!(freqtrade_duration("0:45:00"), "45m");
        assert_eq!(freqtrade_duration("13:12:45.123"), "13h 12m");
        assert_eq!(freqtrade_duration("soon"), "soon");
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn dates_are_short_and_unambiguous() {
        // 2025-12-04T16:05:09Z, a Thursday.
        let ms = 1_764_864_309_000;
        assert_eq!(datetime(ms), "4 Dec, 16:05");
        assert_eq!(day_heading(ms), "Thu, 4 December");
        assert_eq!(short_date(ms), "4 Dec");
        assert_eq!(clock_short(ms), "16:05");
        assert_eq!(date_range(ms - 9 * 86_400_000, ms), "25 Nov – 4 Dec");
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn clock_shows_only_the_time_of_day() {
        // 1970-01-01T01:02:03Z
        assert_eq!(clock(3_723_000), "01:02:03");
    }

    #[test]
    fn relative_times_read_naturally() {
        assert_eq!(ago(5), "just now");
        assert_eq!(ago(120), "2m ago");
        assert_eq!(ago(7200), "2h ago");
        assert_eq!(ago(200_000), "2d ago");
    }
}
