//! A number typed over a readout: read as a hand or a readout writes it, and counted in units of the digit the readout
//! shows last, so a value typed lands where the readout would write it.

/// A number and its places after the point: `+`, `-` or U+2212 before it, a comma read as the point, the side a
/// readout names before it and its unit after it left aside.
pub fn read(text: &str) -> Option<(f64, u32)> {
    let text = text.trim_start_matches(|c: char| c.is_alphabetic() || c.is_whitespace());
    let (negative, rest) = match text.chars().next() {
        Some('-' | '\u{2212}') => (true, &text[text.chars().next().map_or(0, char::len_utf8)..]),
        Some('+') => (false, &text[1..]),
        _ => (false, text),
    };
    let (mut digits, mut places, mut point) = (String::new(), 0, false);
    for c in rest.trim_start().chars() {
        match c {
            '0'..='9' => {
                digits.push(c);
                places += u32::from(point);
            }
            '.' | ',' if !point => {
                digits.push('.');
                point = true;
            }
            _ => break,
        }
    }
    let value: f64 = digits.parse().ok()?;
    Some((if negative { -value } else { value }, places))
}

/// The figure a readout shows, its sign and places as shown, the side and the unit left aside: what a value typed
/// over it starts from.
pub fn figure(readout: &str) -> &str {
    let text = readout.trim_start_matches(|c: char| c.is_alphabetic() || c.is_whitespace());
    let end = text
        .char_indices()
        .find(|&(i, c)| !(c.is_ascii_digit() || matches!(c, '.' | ',') || (i == 0 && matches!(c, '+' | '-' | '\u{2212}'))))
        .map_or(text.len(), |(i, _)| i);
    &text[..end]
}

/// The steps from a readout to a number typed over it, one unit of the readout's last digit a step; none when either
/// holds no number.
pub fn steps(readout: &str, typed: &str) -> i32 {
    let (Some((shown, places)), Some((wanted, _))) = (read(readout), read(typed)) else { return 0 };
    ((wanted - shown) / 10f64.powi(-(places as i32))).round() as i32
}

/// The steps a slider's `−` or `+` moves, in units of the readout's last digit.
pub const PRESS: i32 = 3;

/// What `steps` of a readout's last digit amount to, in its places and unit, unsigned: what a press of `−` or `+` moves,
/// as its tip says; empty where the readout holds no number.
pub fn pressed(readout: &str, steps: i32) -> String {
    let Some(end) = readout.rfind(|c: char| c.is_ascii_digit()) else { return String::new() };
    let start = readout[..end].rfind(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ','))).map_or(0, |i| i + readout[i..].chars().next().map_or(1, char::len_utf8));
    let figure = &readout[start..=end];
    let places = figure.find(['.', ',']).map_or(0, |i| figure.len() - i - 1);
    let amount = f64::from(steps.unsigned_abs()) * 10f64.powi(-(places as i32));
    format!("{amount:.places$}{}", &readout[end + 1..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_typed_counts_in_the_readouts_last_digit() {
        assert_eq!(steps("Warm +0.46 EV", "0.5"), 4);
        assert_eq!(steps("12%", "\u{2212}3"), -15);
        assert_eq!(steps("2.1 px", "2,4"), 3);
        assert_eq!(figure("Green \u{2212}0.06 EV"), "\u{2212}0.06");
        // Twin: a word typed, or a readout holding no number, moves nothing.
        assert_eq!(steps("12%", "abc"), 0);
        assert_eq!(steps("Auto", "3"), 0);
    }

    #[test]
    fn a_press_reads_three_units_of_the_readouts_last_digit() {
        assert_eq!(pressed("+1.50 EV", PRESS), "0.03 EV");
        assert_eq!(pressed("\u{2212}12%", PRESS), "3%");
        assert_eq!(pressed("Warm +0.4 EV", -PRESS), "0.3 EV");
        assert_eq!(pressed("1.2\u{2013}2.4 px", PRESS), "0.3 px");
        // Twins: a readout with no number reads nothing, and a press is never read as a whole unit.
        assert_eq!(pressed("Off", PRESS), "");
        assert_ne!(pressed("+1.50 EV", PRESS), "3 EV");
    }
}
