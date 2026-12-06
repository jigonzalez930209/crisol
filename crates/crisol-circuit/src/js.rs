//! JavaScript text semantics the reference library depends on.
//!
//! Every number the reference renderer prints goes through `Number.prototype.toString`,
//! and the serializer uses `toExponential`. Both differ from Rust's formatting (exponent
//! thresholds, `+` signs, tie rounding), so byte-identical output needs these ports.
//! Offsets follow JavaScript too: they count UTF-16 code units.

/// `String(value)` for a JavaScript number.
pub fn number_to_string(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    if value == 0.0 {
        // `String(-0)` is "0".
        return "0".to_owned();
    }
    let sign = if value < 0.0 { "-" } else { "" };
    // `{:e}` gives the shortest round-trip digits, as ECMAScript requires.
    let (digits, exponent) = shortest_digits(value.abs());
    let k = i64::try_from(digits.len()).unwrap_or(i64::MAX);
    let n = exponent + 1;
    let body = if k <= n && n <= 21 {
        let zeros = usize::try_from(n - k).unwrap_or(0);
        format!("{digits}{}", "0".repeat(zeros))
    } else if 0 < n && n <= 21 {
        let split = usize::try_from(n).unwrap_or(0);
        let (int, frac) = digits.split_at(split.min(digits.len()));
        format!("{int}.{frac}")
    } else if -6 < n && n <= 0 {
        let zeros = usize::try_from(-n).unwrap_or(0);
        format!("0.{}{digits}", "0".repeat(zeros))
    } else {
        let e = n - 1;
        let exp_sign = if e >= 0 { "+" } else { "-" };
        let mut chars = digits.chars();
        let first = chars.next().unwrap_or('0');
        let rest: String = chars.collect();
        if rest.is_empty() {
            format!("{first}e{exp_sign}{}", e.abs())
        } else {
            format!("{first}.{rest}e{exp_sign}{}", e.abs())
        }
    };
    format!("{sign}{body}")
}

/// The shortest decimal digits of a positive finite value and its decimal exponent
/// (`value = d.ddd × 10^exponent`).
///
/// ECMAScript wants the shortest digit count `k` that round-trips and, among the
/// `k`-digit candidates, the one closest to the value. Rust's shortest mode finds `k` but
/// may return another candidate, so the digits are re-derived by exact rounding at `k`.
fn shortest_digits(value: f64) -> (String, i64) {
    let split = |text: &str| -> (String, i64) {
        let (mantissa, exponent) = text.split_once('e').unwrap_or((text, "0"));
        let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
        (digits, exponent.parse().unwrap_or(0))
    };
    let (shortest, _) = split(&format!("{value:e}"));
    let k = shortest.trim_end_matches('0').len().max(1);
    let (digits, exponent) = split(&format!("{value:.*e}", k - 1));
    let digits = digits.trim_end_matches('0');
    (
        if digits.is_empty() {
            "0".to_owned()
        } else {
            digits.to_owned()
        },
        exponent,
    )
}

/// `value.toExponential(fraction_digits)` for a JavaScript number.
///
/// Ties round away from zero ("let n be the larger"), unlike Rust's `{:.4e}`.
pub fn to_exponential(value: f64, fraction_digits: usize) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    let sign = if value < 0.0 { "-" } else { "" };
    let x = value.abs();
    let (mut digits, mut exponent) = if x == 0.0 {
        (vec![0u8; fraction_digits + 1], 0i64)
    } else {
        // The exact decimal expansion of an f64 has at most 767 significant digits.
        let text = format!("{x:.1100e}");
        let (mantissa, exponent) = text.split_once('e').unwrap_or((text.as_str(), "0"));
        let all: Vec<u8> = mantissa.bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect();
        let keep = fraction_digits + 1;
        let mut digits: Vec<u8> = all.iter().take(keep).copied().collect();
        let mut exponent: i64 = exponent.parse().unwrap_or(0);
        if all.get(keep).copied().unwrap_or(0) >= 5 && round_up(&mut digits) {
            exponent += 1;
        }
        (digits, exponent)
    };
    if digits.is_empty() {
        digits.push(0);
        exponent = 0;
    }
    let mut out = String::from(sign);
    let mut iter = digits.iter();
    if let Some(first) = iter.next() {
        out.push(char::from(b'0' + first));
    }
    if fraction_digits > 0 {
        out.push('.');
        for d in iter {
            out.push(char::from(b'0' + d));
        }
    }
    out.push('e');
    out.push(if exponent >= 0 { '+' } else { '-' });
    out.push_str(&exponent.abs().to_string());
    out
}

/// Adds one unit in the last place. Returns true when the carry added a digit, in which
/// case the digits are renormalised to `1000…` with the same length.
fn round_up(digits: &mut [u8]) -> bool {
    for d in digits.iter_mut().rev() {
        if *d == 9 {
            *d = 0;
        } else {
            *d += 1;
            return false;
        }
    }
    if let Some(first) = digits.first_mut() {
        *first = 1;
    }
    true
}

/// `Math.round`: rounds half up (towards positive infinity).
pub fn math_round(value: f64) -> f64 {
    if !value.is_finite() {
        return value;
    }
    let floor = value.floor();
    if value - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// The JavaScript `\s` class (WhiteSpace and LineTerminator), which `trim()` also uses.
pub fn is_space(ch: char) -> bool {
    matches!(
        ch,
        '\u{0009}'
            | '\u{000A}'
            | '\u{000B}'
            | '\u{000C}'
            | '\u{000D}'
            | '\u{0020}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'
            ..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}'
    )
}

/// `String.prototype.trim`.
pub fn trim(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// `string.length`: the length in UTF-16 code units.
pub fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_print_like_javascript() {
        assert_eq!(number_to_string(12.0 * 0.65), "7.800000000000001");
        assert_eq!(number_to_string(1e21), "1e+21");
        assert_eq!(number_to_string(1e-7), "1e-7");
        assert_eq!(number_to_string(0.000001), "0.000001");
        assert_eq!(number_to_string(-0.0), "0");
        assert_eq!(number_to_string(123e-20), "1.23e-18");
        assert_eq!(number_to_string(100.0), "100");
        assert_eq!(number_to_string(123_456_789_012_345_680_000.0), "123456789012345680000");
    }

    #[test]
    fn exponentials_round_ties_up() {
        assert_eq!(to_exponential(12344.5, 4), "1.2345e+4");
        assert_eq!(to_exponential(99999.5, 4), "1.0000e+5");
        assert_eq!(to_exponential(0.0, 4), "0.0000e+0");
        assert_eq!(to_exponential(-12344.5, 4), "-1.2345e+4");
    }

    #[test]
    fn round_matches_math_round() {
        assert!((math_round(-2.5) - -2.0).abs() < f64::EPSILON);
        assert!((math_round(0.49999999999999994)).abs() < f64::EPSILON);
        assert!((math_round(100.5) - 101.0).abs() < f64::EPSILON);
    }
}
