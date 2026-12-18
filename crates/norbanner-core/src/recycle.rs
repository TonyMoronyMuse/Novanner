//! The Recycle Bin's empty/full state, as pure logic: which variant a
//! query result means, the image-cache key of each variant, whether an
//! icon answer from the worker still matches the current state, and how
//! an icon location (`path,index`, as the registry writes it) parses.
//!
//! The variant must travel with the icon request all the way to the
//! pixels: asking the shell for the bin's generic item icon returns the
//! `DefaultIcon` default value (the full bin) whatever the state, which
//! is why the icon stayed "full" after emptying even though every cache
//! layer was invalidated. Callers load the explicit empty/full icon for
//! the variant decided here.

use std::hash::{DefaultHasher, Hash, Hasher};

/// Which Recycle Bin icon a state needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    Empty,
    Full,
}

impl Variant {
    /// The variant for a `SHQueryRecycleBinW` item count (all drives).
    /// A negative count is not documented; it is treated as empty rather
    /// than painting a full bin for a query that made no sense.
    #[must_use]
    pub fn from_items(items: i64) -> Self {
        if items > 0 { Self::Full } else { Self::Empty }
    }

    /// The word the icon request protocol and the log use.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Empty => "vacia",
            Self::Full => "llena",
        }
    }

    /// The variant a request/answer word names; `None` for a plain
    /// (variant-less) request, which must never be answered with the
    /// generic item icon.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "vacia" => Some(Self::Empty),
            "llena" => Some(Self::Full),
            _ => None,
        }
    }

    #[must_use]
    pub fn is_empty(self) -> bool {
        self == Self::Empty
    }
}

/// Whether `next` replaces `current` (the first known state counts, so a
/// plain icon fetched before the first query cannot stay frozen).
#[must_use]
pub fn changed(current: Option<Variant>, next: Variant) -> bool {
    current != Some(next)
}

/// Whether an icon answer for `answer` may be shown while the bin is in
/// state `current`. Strict: a variant-less or previous-state answer is
/// stale and must be discarded, or it can land after the correct icon
/// and freeze the wrong variant until the next flip.
#[must_use]
pub fn accepts(current: Option<Variant>, answer: Option<Variant>) -> bool {
    current.is_some() && current == answer
}

/// The GPU image-cache key of an icon. The Recycle Bin's variants get
/// different keys, so a repaint can never reuse the other variant's
/// bitmap; other ids keep the plain key they always had.
#[must_use]
pub fn image_key(id: &str, variant: Option<Variant>) -> u64 {
    let mut hasher = DefaultHasher::new();
    match variant {
        Some(variant) => (id, variant.as_str()).hash(&mut hasher),
        None => id.hash(&mut hasher),
    }
    hasher.finish()
}

/// An icon location as the registry writes it: `path,index` where the
/// index is an icon index or a negative resource id
/// (`%SystemRoot%\System32\imageres.dll,-55`), a bare path, or a quoted
/// path. Returns the path (quotes stripped, environment variables left
/// for the caller to expand) and the index (0 when absent).
#[must_use]
pub fn parse_icon_location(text: &str) -> Option<(String, i32)> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    // A quoted path may contain commas; the index, if any, follows the
    // closing quote.
    if let Some(rest) = text.strip_prefix('"') {
        let (path, tail) = rest.split_once('"')?;
        let path = path.trim();
        if path.is_empty() {
            return None;
        }
        let index = tail
            .trim()
            .strip_prefix(',')
            .and_then(|n| n.trim().parse::<i32>().ok())
            .unwrap_or(0);
        return Some((path.to_string(), index));
    }
    // Unquoted: only a trailing `,number` is an index; a comma inside
    // the path (a folder named `a,b`) is part of the path.
    if let Some((path, tail)) = text.rsplit_once(',')
        && let Ok(index) = tail.trim().parse::<i32>()
    {
        let path = path.trim();
        return (!path.is_empty()).then(|| (path.to_string(), index));
    }
    Some((text.to_string(), 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variant_follows_the_item_count() {
        assert_eq!(Variant::from_items(0), Variant::Empty);
        assert_eq!(Variant::from_items(1), Variant::Full);
        assert_eq!(Variant::from_items(10_000), Variant::Full);
        assert_eq!(Variant::from_items(-1), Variant::Empty);
    }

    #[test]
    fn variant_words_round_trip_and_plain_is_none() {
        for variant in [Variant::Empty, Variant::Full] {
            assert_eq!(Variant::parse(variant.as_str()), Some(variant));
        }
        assert_eq!(Variant::parse(""), None);
        assert_eq!(Variant::parse("empty"), None);
    }

    #[test]
    fn first_state_and_flips_are_changes() {
        assert!(changed(None, Variant::Empty));
        assert!(changed(Some(Variant::Full), Variant::Empty));
        assert!(changed(Some(Variant::Empty), Variant::Full));
        assert!(!changed(Some(Variant::Empty), Variant::Empty));
        assert!(!changed(Some(Variant::Full), Variant::Full));
    }

    #[test]
    fn only_the_current_variant_answer_is_accepted() {
        assert!(accepts(Some(Variant::Empty), Some(Variant::Empty)));
        assert!(accepts(Some(Variant::Full), Some(Variant::Full)));
        // The previous state's answer landing late must not overwrite.
        assert!(!accepts(Some(Variant::Empty), Some(Variant::Full)));
        assert!(!accepts(Some(Variant::Full), Some(Variant::Empty)));
        // A variant-less (generic icon) answer is never accepted once
        // the state is known, nor before it is.
        assert!(!accepts(Some(Variant::Empty), None));
        assert!(!accepts(None, None));
        assert!(!accepts(None, Some(Variant::Empty)));
    }

    #[test]
    fn each_variant_has_its_own_image_key() {
        let id = "::{645FF040-5081-101B-9F08-00AA002F954E}";
        let empty = image_key(id, Some(Variant::Empty));
        let full = image_key(id, Some(Variant::Full));
        let plain = image_key(id, None);
        assert_ne!(empty, full);
        assert_ne!(empty, plain);
        assert_ne!(full, plain);
        // Stable across calls, so every surface shares one bitmap per
        // variant.
        assert_eq!(empty, image_key(id, Some(Variant::Empty)));
        assert_eq!(full, image_key(id, Some(Variant::Full)));
    }

    #[test]
    fn icon_locations_parse_like_the_registry_writes_them() {
        assert_eq!(
            parse_icon_location(r"%SystemRoot%\System32\imageres.dll,-55"),
            Some((r"%SystemRoot%\System32\imageres.dll".into(), -55))
        );
        assert_eq!(
            parse_icon_location(r"C:\icons\empty.ico,0"),
            Some((r"C:\icons\empty.ico".into(), 0))
        );
        assert_eq!(
            parse_icon_location(r"C:\icons\full.ico"),
            Some((r"C:\icons\full.ico".into(), 0))
        );
        assert_eq!(
            parse_icon_location(r#""C:\my, icons\empty.ico",2"#),
            Some((r"C:\my, icons\empty.ico".into(), 2))
        );
        assert_eq!(
            parse_icon_location(r"C:\a,b\empty.ico"),
            Some((r"C:\a,b\empty.ico".into(), 0))
        );
        assert_eq!(parse_icon_location(""), None);
        assert_eq!(parse_icon_location("  "), None);
        assert_eq!(parse_icon_location(",3"), None);
    }
}
