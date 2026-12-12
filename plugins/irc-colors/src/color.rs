//! A steady color for each person.

/// FNV-1a, which spreads ids that differ in a few digits over every hue.
fn hash(user: u64, seed: &str) -> u64 {
   let mut hash = user
      .to_le_bytes()
      .into_iter()
      .chain(seed.bytes())
      .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
         (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
      });
   // The low bits alone pick the hue, so the high ones are folded in.
   hash ^= hash >> 32;
   hash
}

/// `hsl(hue, saturation%, lightness%)` as an opaque `0xAARRGGBB`.
#[expect(
   clippy::cast_possible_truncation,
   clippy::cast_sign_loss,
   reason = "channels are clamped to a byte"
)]
pub fn hsl(hue: f64, saturation: f64, lightness: f64) -> u32 {
   let saturation = saturation.clamp(0.0, 100.0) / 100.0;
   let lightness = lightness.clamp(0.0, 100.0) / 100.0;
   let spread = saturation * lightness.min(1.0 - lightness);
   let channel = |offset: f64| {
      let k = (offset + hue / 30.0) % 12.0;
      let value = spread.mul_add(-(k - 3.0).min(9.0 - k).clamp(-1.0, 1.0), lightness);
      (value * 255.0).round().clamp(0.0, 255.0) as u32
   };
   0xFF00_0000 | (channel(0.0) << 16) | (channel(8.0) << 8) | channel(4.0)
}

/// The color of `user`, another for each `seed`.
pub fn of(user: u64, seed: &str, saturation: f64, lightness: f64) -> u32 {
   #[expect(clippy::cast_precision_loss, reason = "a hue under 360")]
   let hue = (hash(user, seed) % 360) as f64;
   hsl(hue, saturation, lightness)
}

#[cfg(test)]
mod tests {
   use super::{
      hsl,
      of,
   };

   #[test]
   fn hsl_matches_css() {
      assert_eq!(hsl(0.0, 100.0, 50.0), 0xFFFF_0000);
      assert_eq!(hsl(120.0, 100.0, 50.0), 0xFF00_FF00);
      assert_eq!(hsl(240.0, 100.0, 50.0), 0xFF00_00FF);
      assert_eq!(hsl(210.0, 100.0, 60.0), 0xFF33_99FF);
      assert_eq!(hsl(99.0, 0.0, 100.0), 0xFFFF_FFFF);
   }

   #[test]
   fn colors_are_steady_and_spread() {
      let base = 80_351_110_224_678_912_u64;
      assert_eq!(of(base, "", 100.0, 70.0), of(base, "", 100.0, 70.0));
      assert_ne!(of(base, "", 100.0, 70.0), of(base, "x", 100.0, 70.0));
      let mut colors = (0..40).map(|n| of(base + n, "", 100.0, 70.0)).collect::<Vec<_>>();
      colors.sort_unstable();
      colors.dedup();
      assert!(colors.len() > 30, "{} of 40 colors differ", colors.len());
   }
}
