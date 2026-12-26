use std::collections::HashMap;

use unicode_normalization::UnicodeNormalization;

use crate::wallhaven::Tag;

fn category_leaf(category: &str) -> &str {
    category.rsplit('>').next().unwrap_or("").trim()
}

pub fn is_artist_tag(tag: &Tag) -> bool {
    tag.name
        .trim()
        .get(0..7)
        .map(|p| p.eq_ignore_ascii_case("artist:"))
        .unwrap_or(false)
        || category_leaf(&tag.category)
            .to_lowercase()
            .starts_with("artist")
}

pub fn sanitize_component(raw: &str) -> String {
    let nfc: String = raw.nfc().collect();
    let lower = nfc.to_lowercase();
    let nfc2: String = lower.nfc().collect();

    let mut out = String::new();
    let mut prev_underscore = true;
    for c in nfc2.chars() {
        if c.is_whitespace()
            || c.is_control()
            || c == '_'
            || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
        {
            if !prev_underscore {
                out.push('_');
                prev_underscore = true;
            }
        } else {
            out.push(c);
            prev_underscore = false;
        }
    }

    let trimmed = out.trim_matches('_').to_string();
    trimmed.trim_start_matches('.').to_string()
}

pub fn artist_from_tags(tags: &[Tag]) -> Option<String> {
    for tag in tags {
        let value = if tag
            .name
            .trim()
            .get(0..7)
            .map(|p| p.eq_ignore_ascii_case("artist:"))
            .unwrap_or(false)
        {
            tag.name.trim()[7..].trim().to_string()
        } else if category_leaf(&tag.category)
            .to_lowercase()
            .starts_with("artist")
        {
            tag.name.trim().to_string()
        } else {
            continue;
        };
        let sanitized = sanitize_component(&value);
        if !sanitized.is_empty() {
            return Some(sanitized);
        }
    }
    None
}

pub fn top_tags<'a>(tags: &'a [Tag], counts: &HashMap<String, u64>) -> Vec<&'a Tag> {
    let mut eligible: Vec<&'a Tag> = tags.iter().filter(|t| !is_artist_tag(t)).collect();
    eligible.sort_by(|a, b| {
        let ca = counts.get(&a.id).copied().unwrap_or(0);
        let cb = counts.get(&b.id).copied().unwrap_or(0);
        cb.cmp(&ca)
    });
    eligible.truncate(4);
    eligible
}

pub fn truncate_to_bytes(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

pub fn with_suffix(name: &str, n: u32) -> String {
    if n == 0 {
        return name.to_string();
    }
    match name.rfind('.') {
        Some(idx) if idx > 0 => format!("{}_{}.{}", &name[..idx], n, &name[idx + 1..]),
        _ => format!("{name}_{n}"),
    }
}

pub fn planned_filename(
    tags: &[Tag],
    counts: &HashMap<String, u64>,
    fallback_tag: &str,
    ext: &str,
) -> String {
    let ext = if ext.is_empty() { "jpg" } else { ext };
    let mut parts: Vec<String> = top_tags(tags, counts)
        .iter()
        .map(|t| sanitize_component(&t.name))
        .filter(|s| !s.is_empty())
        .collect();
    let artist = artist_from_tags(tags).unwrap_or_else(|| "unknown".to_string());
    let fallback = sanitize_component(fallback_tag);
    let fallback = if fallback.is_empty() {
        "wallhaven".to_string()
    } else {
        fallback
    };

    let budget = 200usize.saturating_sub(ext.len() + 1);
    let marker = "-by-";
    let marker_len = marker.len();

    loop {
        let tag_part = if parts.is_empty() {
            fallback.clone()
        } else {
            parts.join("_")
        };
        let stem = format!("{tag_part}-by-{artist}");
        if stem.len() <= budget {
            return format!("{stem}.{ext}");
        }
        if parts.len() > 1 {
            parts.pop();
            continue;
        }

        if budget <= marker_len {
            let stem = truncate_to_bytes(&stem, budget).to_string();
            return format!("{stem}.{ext}");
        }
        let tag_budget = budget.saturating_sub(marker_len + 1);
        let mut tag_part = truncate_to_bytes(&tag_part, tag_budget).to_string();
        if tag_part.is_empty() {
            tag_part = "wallhaven".to_string();
        }
        let remaining = budget - tag_part.len() - marker_len;
        let artist_trunc = truncate_to_bytes(&artist, remaining);
        return format!("{tag_part}-by-{artist_trunc}.{ext}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(id: &str, name: &str, category: &str) -> Tag {
        Tag {
            id: id.to_string(),
            name: name.to_string(),
            category: category.to_string(),
        }
    }

    fn counts(pairs: &[(&str, u64)]) -> HashMap<String, u64> {
        pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }

    #[test]
    fn artist_detected_by_category() {
        let tags = vec![
            tag("1", "anime girls", "Anime & Manga > Characters"),
            tag("185322", "ulup", "People > Artists"),
        ];
        assert_eq!(artist_from_tags(&tags).as_deref(), Some("ulup"));
        assert!(is_artist_tag(&tags[1]));
        assert!(!is_artist_tag(&tags[0]));
    }

    #[test]
    fn artist_detected_by_prefix() {
        let tags = vec![
            tag("1", "cityscape", "Miscellaneous"),
            tag("2", "artist:Rella Art", "People"),
        ];
        assert_eq!(artist_from_tags(&tags).as_deref(), Some("rella_art"));
    }

    #[test]
    fn artist_prefix_is_case_insensitive() {
        let tags = vec![tag("1", "Artist: Rella Art", "")];
        assert_eq!(artist_from_tags(&tags).as_deref(), Some("rella_art"));
        assert_eq!(artist_from_tags(&[]), None);
        assert_eq!(artist_from_tags(&[tag("2", "artwork", "")]), None);
    }

    #[test]
    fn top_tags_rank_by_count_then_page_order() {
        let tags = vec![
            tag("a", "aa", "Misc"),
            tag("b", "bb", "Misc"),
            tag("c", "cc", "Misc"),
            tag("d", "dd", "Misc"),
            tag("e", "ee", "Misc"),
            tag("art", "ulup", "People > Artists"),
        ];
        let c = counts(&[("e", 900), ("b", 100), ("a", 500), ("c", 200)]);
        let top = top_tags(&tags, &c);
        let names: Vec<&str> = top.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, vec!["ee", "aa", "cc", "bb"]);
    }

    #[test]
    fn top_tags_fall_back_to_page_order() {
        let tags = vec![
            tag("a", "aa", "Misc"),
            tag("b", "bb", "Misc"),
            tag("c", "cc", "Misc"),
            tag("d", "dd", "Misc"),
            tag("e", "ee", "Misc"),
        ];
        let top = top_tags(&tags, &HashMap::new());
        let names: Vec<&str> = top.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, vec!["aa", "bb", "cc", "dd"]);
    }

    #[test]
    fn sanitize_components() {
        assert_eq!(sanitize_component("Cyberpunk 2077"), "cyberpunk_2077");
        assert_eq!(
            sanitize_component("a/b\\c:d*e?f\"g<h>i|j"),
            "a_b_c_d_e_f_g_h_i_j"
        );
        assert_eq!(sanitize_component("  already__there  "), "already_there");
        assert_eq!(sanitize_component(".hidden tag"), "hidden_tag");
        assert_eq!(sanitize_component("Rella Art"), "rella_art");
    }

    #[test]
    fn planned_filename_with_artist_and_counts() {
        let tags = vec![
            tag("1", "cityscape", "Misc"),
            tag("2", "night", "Misc"),
            tag("3", "rain", "Misc"),
            tag("4", "road", "Misc"),
            tag("5", "car", "Misc"),
            tag("6", "ulup", "People > Artists"),
        ];
        let c = counts(&[("5", 900), ("3", 800), ("1", 700), ("2", 600), ("4", 10)]);
        let name = planned_filename(&tags, &c, "wallhaven_abc123", "png");
        assert_eq!(name, "car_rain_cityscape_night-by-ulup.png");
    }

    #[test]
    fn planned_filename_without_artist() {
        let tags = vec![
            tag("1", "Cyberpunk 2077", "Misc"),
            tag("2", "old car", "Misc"),
        ];
        let name = planned_filename(&tags, &HashMap::new(), "wallhaven_abc123", "jpg");
        assert_eq!(name, "cyberpunk_2077_old_car-by-unknown.jpg");
    }

    #[test]
    fn planned_filename_fallback_and_empty_ext() {
        let name = planned_filename(&[], &HashMap::new(), "wallhaven_v927xp", "");
        assert_eq!(name, "wallhaven_v927xp-by-unknown.jpg");
    }

    #[test]
    fn planned_filename_stays_in_budget() {
        let tags: Vec<Tag> = (0..60)
            .map(|i| {
                tag(
                    &format!("t{i}"),
                    &format!("a fairly long descriptive tag number {i}"),
                    "Misc",
                )
            })
            .collect();
        let name = planned_filename(&tags, &HashMap::new(), "wallhaven_1", "jpg");
        assert!(name.len() <= 200);
        assert!(name.ends_with("-by-unknown.jpg"));
    }

    #[test]
    fn suffix_inserts_before_extension() {
        assert_eq!(with_suffix("a_b-by-c.jpg", 0), "a_b-by-c.jpg");
        assert_eq!(with_suffix("a_b-by-c.jpg", 2), "a_b-by-c_2.jpg");
        assert_eq!(with_suffix("noext", 3), "noext_3");
    }

    #[test]
    fn truncation_respects_char_boundaries() {
        let s = "caf\u{00e9} \u{4e16}\u{754c}";
        let t = truncate_to_bytes(s, 7);
        assert!(t.len() <= 7);
        assert!(s.starts_with(t));
    }
}
