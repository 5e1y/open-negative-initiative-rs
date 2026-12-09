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
}
