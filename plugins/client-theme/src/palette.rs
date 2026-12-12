//! A whole client palette from one background color.

type Rgb = [u8; 3];

const BLACK: Rgb = [0; 3];
const WHITE: Rgb = [255; 3];
/// The luminance where white and black text read equally well (WCAG).
const MIDDLE: f64 = 0.18;

pub fn hex(text: &str) -> Option<Rgb> {
   let digits = text.trim().trim_start_matches('#');
   if digits.len() != 6 || !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
      return None;
   }
   let [_, red, green, blue] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
   Some([red, green, blue])
}

/// `share` of `to` over `from`.
#[expect(
   clippy::cast_possible_truncation,
   clippy::cast_sign_loss,
   reason = "a blend of two bytes is a byte"
)]
fn mix(from: Rgb, to: Rgb, share: f64) -> Rgb {
   std::array::from_fn(|at| {
      let (from, to) = (f64::from(from[at]), f64::from(to[at]));
      (to - from).mul_add(share, from).round() as u8
   })
}

fn luminance(color: Rgb) -> f64 {
   let [red, green, blue] = color.map(|channel| {
      let channel = f64::from(channel) / 255.0;
      if channel <= 0.04045 {
         channel / 12.92
      } else {
         ((channel + 0.055) / 1.055).powf(2.4)
      }
   });
   0.0722_f64.mul_add(blue, 0.2126_f64.mul_add(red, 0.7152 * green))
}

/// Theme CSS that turns every surface into shades of `base`, in light mode
/// where dark text reads better on it. `accent` colors buttons and links, and
/// `None` keeps Discord's.
pub fn css(base: Rgb, accent: Option<Rgb>) -> String {
   let light = luminance(base) > MIDDLE;
   // Panels sit darker than the chat, and popups stand out towards white.
   let (ink, deep, side, raised) =
      if light { (BLACK, 0.12, 0.06, 0.3) } else { (WHITE, 0.36, 0.2, 0.08) };
   let mut variables = vec![
      ("bg-tertiary", mix(base, BLACK, deep)),
      ("bg-secondary", mix(base, BLACK, side)),
      ("bg-primary", base),
      ("bg-elevated", mix(base, WHITE, raised)),
      ("text-normal", mix(base, ink, 0.94)),
      ("text-muted", mix(base, ink, 0.72)),
      ("ui-border-color", mix(base, ink, 0.16)),
   ];
   variables.extend(accent.map(|accent| ("accent-color", accent)));
   let mut css = String::from(if light { "/* @mode light */ :root {" } else { ":root {" });
   for (name, [red, green, blue]) in variables {
      css.push_str(&format!(" --{name}: #{red:02x}{green:02x}{blue:02x};"));
   }
   css.push_str(" }");
   css
}

#[cfg(test)]
mod tests {
   use super::{
      BLACK,
      MIDDLE,
      WHITE,
      css,
      hex,
      luminance,
      mix,
   };

   #[test]
   fn reads_hex() {
      assert_eq!(hex(" #1a2B3c "), Some([0x1A, 0x2B, 0x3C]));
      assert_eq!(hex("1a2b3c"), Some([0x1A, 0x2B, 0x3C]));
      for bad in ["", "#fff", "#12345g", "+12345", "red"] {
         assert_eq!(hex(bad), None, "{bad}");
      }
   }

   #[test]
   fn picks_the_mode_that_reads() {
      assert!(css([0x31, 0x33, 0x38], None).starts_with(":root { --bg-tertiary: #"));
      assert!(css([0xF2, 0xE6, 0xFF], None).starts_with("/* @mode light */"));
      assert!(!css(BLACK, None).contains("accent"));
      assert!(css(BLACK, Some([255, 0, 0])).contains("--accent-color: #ff0000;"));
   }

   #[test]
   fn text_stays_readable_on_every_grey() {
      for level in 0..=255 {
         let base = [level; 3];
         let ink = if luminance(base) > MIDDLE { BLACK } else { WHITE };
         let (a, b) = (
            luminance(base) + 0.05,
            luminance(mix(base, ink, 0.94)) + 0.05,
         );
         let contrast = a.max(b) / a.min(b);
         assert!(contrast >= 4.0, "{level}: {contrast}");
      }
   }
}
