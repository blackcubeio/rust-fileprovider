//! A colour as the image stack is told it — the background of `pad()`. Intervention Image reads it through its
//! decoders, in their order: hexadecimal (`Colors/Rgb/Decoders/HexColorDecoder.php`), `rgb()` and `rgba()`
//! (`StringColorDecoder.php`), `transparent` (`TransparentColorDecoder.php`), an HTML name
//! (`HtmlColornameDecoder.php`). The `cmyk()`, `hsv()` and `hsl()` writings the PHP also reads are not read here.

use crate::error::FileProviderError;
use crate::html_color_names::HTML_COLOR_NAMES;

/// Red, green, blue and alpha, from 0 to 255; an alpha of 255 is opaque.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Color {
    pub(crate) red: i32,
    pub(crate) green: i32,
    pub(crate) blue: i32,
    pub(crate) alpha: i32,
}

impl Color {
    pub(crate) const WHITE: Color = Color {
        red: 255,
        green: 255,
        blue: 255,
        alpha: 255,
    };
    /// The colour of an empty canvas — the default background of `Cloner::cloneEmpty()`.
    pub(crate) const TRANSPARENT_WHITE: Color = Color {
        red: 255,
        green: 255,
        blue: 255,
        alpha: 0,
    };

    /// `ColorProcessor::colorToNative()` of the GD driver: the alpha brought from 255-0 to 0-127, rounded up.
    pub(crate) fn to_native(self) -> i32 {
        let alpha = ((f64::from(self.alpha) * -127.0) / 255.0 + 127.0).ceil() as i32;

        (alpha << 24) + (self.red << 16) + (self.green << 8) + self.blue
    }

    /// The colour a text tells, as the decoders of Intervention Image read it.
    pub(crate) fn decode(input: &str) -> Result<Color, FileProviderError> {
        // `$` of a PCRE pattern also matches before a last line feed.
        let told = input.strip_suffix('\n').unwrap_or(input);
        let lowercase = input.to_ascii_lowercase();
        let named = HTML_COLOR_NAMES
            .binary_search_by(|(name, _)| (*name).cmp(lowercase.as_str()))
            .ok()
            .and_then(|index| decode_hex(HTML_COLOR_NAMES[index].1));

        decode_hex(told)
            .or_else(|| decode_rgb(told))
            .or(if lowercase == "transparent" {
                Some(Color::TRANSPARENT_WHITE)
            } else {
                None
            })
            .or(named)
            .ok_or_else(FileProviderError::unable_to_decode_input)
    }
}

/// `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, with or without the `#`.
fn decode_hex(input: &str) -> Option<Color> {
    let hex = input.strip_prefix('#').unwrap_or(input);
    let is_hex = hex.bytes().all(|byte| byte.is_ascii_hexdigit());
    let digit = |index: usize| i32::from_str_radix(&hex[index..index + 1], 16).unwrap_or_default();
    let pair = |index: usize| i32::from_str_radix(&hex[index..index + 2], 16).unwrap_or_default();

    match (is_hex, hex.len()) {
        (true, 3) => Some(Color {
            red: digit(0) * 17,
            green: digit(1) * 17,
            blue: digit(2) * 17,
            alpha: 255,
        }),
        (true, 4) => Some(Color {
            red: digit(0) * 17,
            green: digit(1) * 17,
            blue: digit(2) * 17,
            alpha: digit(3) * 17,
        }),
        (true, 6) => Some(Color {
            red: pair(0),
            green: pair(2),
            blue: pair(4),
            alpha: 255,
        }),
        (true, 8) => Some(Color {
            red: pair(0),
            green: pair(2),
            blue: pair(4),
            alpha: pair(6),
        }),
        _ => None,
    }
}

/// `rgb(r, g, b)`, `rgba(r, g, b, a)`, with an `s` before them or not: a channel is a number or a percentage, the
/// alpha a number from 0 to 1 or a percentage.
fn decode_rgb(input: &str) -> Option<Color> {
    let lowercase = input.to_ascii_lowercase();
    let unprefixed = lowercase.strip_prefix('s').unwrap_or(&lowercase);
    let arguments = unprefixed
        .strip_prefix("rgba(")
        .or_else(|| unprefixed.strip_prefix("rgb("))
        .and_then(|rest| rest.strip_suffix(')'));
    let parts: Vec<&str> = arguments
        .map(|arguments| arguments.split(',').collect())
        .unwrap_or_default();
    // After a comma, one space at most.
    let values: Vec<&str> = parts
        .iter()
        .enumerate()
        .map(|(index, part)| {
            if index == 0 {
                *part
            } else {
                part.strip_prefix(' ').unwrap_or(part)
            }
        })
        .collect();
    let mut color = None;

    if (values.len() == 3 || values.len() == 4) && values[..3].iter().all(|value| is_channel(value)) == true {
        let alpha = match values.get(3) {
            Some(value) => decode_alpha(value),
            None => Some(255),
        };

        color = alpha.map(|alpha| Color {
            red: decode_channel(values[0]),
            green: decode_channel(values[1]),
            blue: decode_channel(values[2]),
            alpha,
        });
    }

    color.filter(|color: &Color| {
        [color.red, color.green, color.blue, color.alpha]
            .iter()
            .all(|channel| (0..=255).contains(channel))
    })
}

/// `[0-9\.]+%?`.
fn is_channel(value: &str) -> bool {
    let number = value.strip_suffix('%').unwrap_or(value);

    number.is_empty() == false && number.bytes().all(|byte| byte.is_ascii_digit() || byte == b'.')
}

/// `intval()` of a channel, a percentage brought to 255 and rounded.
fn decode_channel(value: &str) -> i32 {
    match value.strip_suffix('%') {
        Some(percentage) => (leading_float(percentage) / 100.0 * 255.0).round() as i32,
        None => leading_float(value) as i32,
    }
}

/// `(?:1)|(?:1\.0*)|(?:0)|(?:0?\.\d+%?)|(?:\d{1,3}%)`: the alpha from 0 to 1 brought to 255 and rounded, a
/// percentage divided by 2.55 and rounded.
fn decode_alpha(value: &str) -> Option<i32> {
    let is_digits = |digits: &str| digits.is_empty() == false && digits.bytes().all(|byte| byte.is_ascii_digit());
    let fraction = value.strip_prefix('0').unwrap_or(value).strip_prefix('.');
    let mut alpha = None;

    if value == "1"
        || value == "0"
        || value
            .strip_prefix("1.")
            .is_some_and(|zeros| zeros.bytes().all(|byte| byte == b'0'))
    {
        alpha = Some((leading_float(value) * 255.0).round() as i32);
    } else if let Some(fraction) = fraction
        && is_digits(fraction.strip_suffix('%').unwrap_or(fraction)) == true
    {
        // A percentage that starts with a dot is read by `intval()`: zero.
        alpha = Some(if fraction.ends_with('%') == true {
            0
        } else {
            (leading_float(value) * 255.0).round() as i32
        });
    } else if let Some(percentage) = value.strip_suffix('%')
        && is_digits(percentage) == true
        && percentage.len() <= 3
    {
        alpha = Some((percentage.parse::<f64>().unwrap_or_default() / 2.55).round() as i32);
    }

    alpha
}

/// `floatval()` of digits and dots: the number the text starts with, up to its second dot.
fn leading_float(value: &str) -> f64 {
    let mut end = 0;
    let mut has_dot = false;

    for (index, byte) in value.bytes().enumerate() {
        if byte == b'.' && has_dot == false {
            has_dot = true;
        } else if byte.is_ascii_digit() == false {
            break;
        }
        end = index + 1;
    }

    value[..end].parse::<f64>().unwrap_or_default()
}
