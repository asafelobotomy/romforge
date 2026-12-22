//! Titles found by what the owner types: whole, or in part.

use super::{TitleIndex, TitleKey, is_hard, key, score_keys};

/// What typing part of a title is worth, at most: under "every word of one
/// side" (0.85), so a partly typed title never counts as the title.
const PART_TYPED: f32 = 0.8;

/// How well `title` holds every word of what the owner typed, each word a
/// whole one or the start of one ("zelda", "super mario wor"): 0.5 up to
/// [`PART_TYPED`] by how much of the title that is; 0 when a word is missing.
/// Unlike [`score_keys`], a number only the title has doesn't rule it out
/// ("goldeneye" finds "GoldenEye 007"); one only the text has does.
fn holds(text: &TitleKey, title: &TitleKey) -> f32 {
    let mut left: Vec<&String> = title.main.iter().chain(&title.sub).collect();
    let (total, mut typed) = (left.len(), 0);
    for w in text.main.iter().chain(&text.sub) {
        let fits = |x: &&String| {
            if is_hard(w) {
                *x == w
            } else {
                x.starts_with(w.as_str())
            }
        };
        // The whole word before one that only starts with it.
        let Some(i) = left
            .iter()
            .position(|x| *x == w)
            .or_else(|| left.iter().position(fits))
        else {
            return 0.0;
        };
        left.swap_remove(i);
        typed += 1;
    }
    if typed == 0 {
        return 0.0;
    }
    0.5 + (PART_TYPED - 0.5) * typed as f32 / total as f32
}

/// How well a title answers a text the owner typed to find it: [`super::score`],
/// or as part of a title when that is more.
pub fn score_typed(text: &str, title: &str) -> f32 {
    let (q, t) = (key(text), key(title));
    score_keys(&q, &t).max(holds(&q, &t))
}

impl TitleIndex {
    /// Titles that answer a text the owner typed ([`score_typed`]), whole or
    /// in part, best first, ties by name; at most `limit`.
    pub fn find_typed(&self, text: &str, limit: usize) -> Vec<(String, f32)> {
        let q = key(text);
        let scored = self
            .entries
            .iter()
            .map(|(k, t)| (t, score_keys(&q, k).max(holds(&q, k))));
        let mut out: Vec<(String, f32)> = scored
            .filter(|(_, s)| *s > 0.0)
            .map(|(t, s)| (t.clone(), s))
            .collect();
        out.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        out.truncate(limit);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_of_a_title_finds_it() {
        let zelda = "Legend of Zelda, The - A Link to the Past (USA)";
        for text in ["zelda", "zelda link", "legend of zel", "link to the past"] {
            assert!(score_typed(text, zelda) >= 0.5, "{text}");
        }
        // Part of a title is never as good as the title.
        assert!(score_typed("zelda", zelda) < 0.85);
        assert!(score_typed("zelda", zelda) < score_typed("zelda", "Zelda (USA)"));
        // A number only the title has is what is left to type.
        assert!(score_typed("goldeneye", "GoldenEye 007 (USA)") >= 0.5);
        assert_eq!(score_typed("zelda 3", zelda), 0.0);
        assert!(score_typed("zelda metroid", zelda) < 0.5);
        assert_eq!(score_typed("", zelda), 0.0);
    }

    #[test]
    fn typed_words_are_looked_for_in_every_title() {
        let titles = [
            "GoldenEye 007 (USA)",
            "Super Mario 64 (USA)",
            "Super Mario World (USA)",
        ];
        let index = TitleIndex::new(titles.map(str::to_owned));
        let names = |t: &str| {
            index
                .find_typed(t, 10)
                .into_iter()
                .map(|f| f.0)
                .collect::<Vec<_>>()
        };
        assert_eq!(names("golden"), ["GoldenEye 007 (USA)"]);
        assert_eq!(names("mario").len(), 2);
        assert_eq!(names("super mario 64")[0], "Super Mario 64 (USA)");
        assert_eq!(index.find_typed("mario", 1).len(), 1);
    }
}
