//! Color codes written in text.

/// One code as written, with its color as `0xAARRGGBB`, always opaque.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Code {
   pub text:  String,
   pub color: u32,
}

/// The first `limit` different color codes in `text`: `#rgb`, `#rrggbb`,
/// `#rrggbbaa`, `rgb()`, `rgba()`, `hsl()` and `hsla()`.
pub fn find(text: &str, limit: usize) -> Vec<Code> {
   let mut found = Vec::<Code>::new();
   let mut previous = ' ';
   let mut skip_to = 0;
   for (at, letter) in text.char_indices() {
      if found.len() >= limit {
         break;
      }
      let starts = at >= skip_to && !previous.is_alphanumeric() && !"#&/<_".contains(previous);
      previous = letter;
      if !starts {
         continue;
      }
      let rest = &text[at..];
      let Some((length, color)) = hex(rest).or_else(|| function(rest)) else {
         continue;
      };
      skip_to = at + length;
      let code = Code {
         text: rest[..length].to_owned(),
         color,
      };
      if !found.contains(&code) {
         found.push(code);
      }
   }
   found
}

fn hex(rest: &str) -> Option<(usize, u32)> {
   let digits = rest.strip_prefix('#')?;
   let count = digits.bytes().take_while(u8::is_ascii_hexdigit).count();
   if digits[count..].starts_with(|next: char| next.is_alphanumeric() || next == '_') {
      return None;
   }
   let color = match count {
      // All digits is more often an issue or a ticket than a color.
      3 if digits[..3].bytes().any(|digit| !digit.is_ascii_digit()) => {
         digits[..3].chars().fold(0, |color, digit| {
            (color << 8) | (digit.to_digit(16).unwrap_or(0) * 0x11)
         })
      },
      6 | 8 => u32::from_str_radix(&digits[..6], 16).ok()?,
      _ => return None,
   };
   Some((count + 1, 0xFF00_0000 | color))
}

fn function(rest: &str) -> Option<(usize, u32)> {
   let open = rest.find('(')?;
   let hue = match rest.get(..open)?.to_ascii_lowercase().as_str() {
      "rgb" | "rgba" => false,
      "hsl" | "hsla" => true,
      _ => return None,
   };
   let close = rest.find(')').filter(|close| *close < 48)?;
   let values = rest
      .get(open + 1..close)?
      .split([',', ' ', '/'])
      .filter(|value| !value.is_empty())
      .map(|value| {
         value
            .trim_end_matches("deg")
            .trim_end_matches('%')
            .parse::<f64>()
            .ok()
      })
      .collect::<Option<Vec<_>>>()?;
   let (3 | 4, &[first, second, third, ..]) = (values.len(), values.as_slice()) else {
      return None;
   };
   let limits = if hue { (360.0, 100.0) } else { (255.0, 255.0) };
   // NaN is in no range.
   if !(0.0..=limits.0).contains(&first)
      || !(0.0..=limits.1).contains(&second)
      || !(0.0..=limits.1).contains(&third)
   {
      return None;
   }
   let color = if hue {
      hsl(first, second / 100.0, third / 100.0)
   } else {
      pack(first, second, third)
   };
   Some((close + 1, color))
}

#[expect(
   clippy::cast_possible_truncation,
   clippy::cast_sign_loss,
   reason = "channels are clamped to a byte"
)]
fn pack(red: f64, green: f64, blue: f64) -> u32 {
   let byte = |value: f64| value.round().clamp(0.0, 255.0) as u32;
   0xFF00_0000 | (byte(red) << 16) | (byte(green) << 8) | byte(blue)
}

fn hsl(hue: f64, saturation: f64, lightness: f64) -> u32 {
   let spread = saturation * lightness.min(1.0 - lightness);
   let channel = |offset: f64| {
      let k = (offset + hue / 30.0) % 12.0;
      spread.mul_add(-(k - 3.0).min(9.0 - k).clamp(-1.0, 1.0), lightness) * 255.0
   };
   pack(channel(0.0), channel(8.0), channel(4.0))
}

#[cfg(test)]
mod tests {
   use super::find;

   fn colors(text: &str) -> Vec<u32> {
      find(text, 6)
         .iter()
         .map(|code| code.color & 0xFF_FFFF)
         .collect()
   }

   #[test]
   fn reads_every_form() {
      for (text, color) in [
         ("try #ff8800!", 0xFF_8800),
         ("#F80", 0xFF_8800),
         ("#ff880080", 0xFF_8800),
         ("rgb(255, 136, 0)", 0xFF_8800),
         ("RGBA(255 136 0 / 0.5)", 0xFF_8800),
         ("hsl(120, 100%, 50%)", 0x00_FF00),
         ("(hsla(240deg 100% 50% / 1))", 0x00_00FF),
      ] {
         assert_eq!(colors(text), [color], "{text}");
      }
   }

   #[test]
   fn leaves_other_text_alone() {
      for text in [
         "issue #123",
         "#general",
         "#beefy",
         "#12345",
         "<#123456789012345678>",
         "https://example.com/#abcdef",
         "&#abc;",
         "rgb(300, 0, 0)",
         "rgb(nan, 0, 0)",
         "rgb(1, 2)",
         "rgb(1, 2, 3, 4, 5)",
         "rgb(",
         "burgb(1,2,3)",
         "\u{e9}#\u{e9}(",
         "#",
      ] {
         assert!(colors(text).is_empty(), "{text}");
      }
   }

   #[test]
   fn keeps_order_drops_repeats_and_stops_at_the_limit() {
      assert_eq!(
         find("#aaaaaa #bbbbbb #aaaaaa #cccccc", 2)
            .iter()
            .map(|code| code.text.as_str())
            .collect::<Vec<_>>(),
         ["#aaaaaa", "#bbbbbb"]
      );
   }
}
