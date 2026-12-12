//! Tone indicators, like `/srs`, and what they mean.

/// Each indicator with its meaning, from Nightcord's table.
const TONES: &[(&str, &str)] = &[
   ("j", "Joking"),
   ("hj", "Half Joking"),
   ("s", "Sarcastic"),
   ("sarc", "Sarcastic"),
   ("gen", "Genuine"),
   ("g", "Genuine"),
   ("genq", "Genuine Question"),
   ("gq", "Genuine Question"),
   ("srs", "Serious"),
   ("nsrs", "Non-Serious"),
   ("pos", "Positive Connotation"),
   ("pc", "Positive Connotation"),
   ("neu", "Neutral Connotation"),
   ("neg", "Negative Connotation"),
   ("nc", "Negative Connotation"),
   ("p", "Platonic"),
   ("r", "Romantic"),
   ("a", "Alterous"),
   ("c", "Copypasta"),
   ("l", "Lyrics"),
   ("ly", "Lyrics"),
   ("lh", "Light-Hearted"),
   ("nm", "Not Mad"),
   ("lu", "A Little Upset"),
   ("nbh", "Not Directed At Anybody Here"),
   ("nay", "Not Directed At You"),
   ("ay", "Directed At You"),
   ("nsb", "Not Subtweeting"),
   ("x", "Sexual Intent"),
   ("sx", "Sexual Intent"),
   ("nx", "Non-Sexual Intent"),
   ("nsx", "Non-Sexual Intent"),
   ("rh", "Rhetorical Question"),
   ("rt", "Rhetorical Question"),
   ("t", "Teasing"),
   ("ij", "Inside Joke"),
   ("m", "Metaphorically"),
   ("li", "Literally"),
   ("hyp", "Hyperbole"),
   ("ex", "Exaggeration"),
   ("f", "Fake"),
   ("q", "Quote"),
   ("th", "Threat"),
   ("cb", "Clickbait"),
   ("ref", "Reference"),
   ("nf", "Not Forced"),
   ("nbr", "Not Being Rude"),
   ("ot", "Off-Topic"),
   ("nj", "Not Joking"),
   ("naj", "Not A Joke"),
];

/// `jk=Joking; srs=Serious` as pairs.
pub fn custom(text: &str) -> Vec<(String, String)> {
   text
      .split(';')
      .filter_map(|entry| entry.split_once('='))
      .map(|(tone, meaning)| (tone.trim().to_lowercase(), meaning.trim().to_owned()))
      .filter(|(tone, meaning)| !tone.is_empty() && !meaning.is_empty())
      .collect()
}

/// What the indicators in `text` mean, each once, in order. An indicator is a
/// word of its own after `prefix`, with punctuation allowed behind it. Code is
/// skipped.
pub fn meanings(text: &str, prefix: &str, custom: &[(String, String)]) -> Vec<String> {
   let mut found = Vec::<String>::new();
   if prefix.is_empty() {
      return found;
   }
   let plain = text.split('`').step_by(2);
   for word in plain.flat_map(str::split_whitespace) {
      let Some(tone) = word.strip_prefix(prefix) else {
         continue;
      };
      let tone = tone
         .trim_end_matches(|end: char| !end.is_alphanumeric() && end != '/' && end != '_')
         .to_lowercase();
      let meaning = custom
         .iter()
         .map(|(name, meaning)| (name.as_str(), meaning.as_str()))
         .chain(TONES.iter().copied())
         .find(|(name, _)| *name == tone);
      if let Some((_, meaning)) = meaning
         && !found.iter().any(|known| known == meaning)
      {
         found.push(meaning.to_owned());
      }
   }
   found
}

#[cfg(test)]
mod tests {
   use super::{
      custom,
      meanings,
   };

   #[test]
   fn finds_indicators_as_words() {
      assert_eq!(meanings("I love mondays /s", "/", &[]), ["Sarcastic"]);
      assert_eq!(meanings("are you ok? /GENQ, /srs.", "/", &[]), [
         "Genuine Question",
         "Serious"
      ]);
      assert_eq!(meanings("/j /j", "/", &[]), ["Joking"]);
      assert_eq!(meanings("no \\srs", "\\", &[]), ["Serious"]);
   }

   #[test]
   fn leaves_other_text_alone() {
      for text in ["and/or", "/shrug", "s/a/b", "/s/find/replace", "`/srs`", "/", "srs", "/p/"] {
         assert!(meanings(text, "/", &[]).is_empty(), "{text}");
      }
      assert!(meanings("srs", "", &[]).is_empty());
   }

   #[test]
   fn custom_indicators_win() {
      let custom = custom("jk=Just Kidding; srs = Very Serious;; =x; y=");
      assert_eq!(custom.len(), 2);
      assert_eq!(meanings("/jk /srs", "/", &custom), ["Just Kidding", "Very Serious"]);
   }
}
