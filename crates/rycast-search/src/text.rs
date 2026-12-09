//! The one fold every search shares, and [`SearchText`]: a string folded once per index change
//! so the per-keystroke scorer walks plain `char`s by index.
//!
//! Ports `FuzzyMatch.normalized` (`Tinycast/Features/Launcher/Model/SearchRelevance.swift`) and
//! `SearchText` (`Tinycast/Features/Launcher/Model/LauncherMatch.swift`).

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::romanize;

/// Folds case, diacritics and width, locale-independently: a Turkish fold would map `I` to `ı`
/// and orphan every stored frecency key. Matching, frecency keys and dedup all call this.
pub fn fold(value: &str) -> String {
    // Below U+00AD (soft hyphen, the first format character) a plain lowercase is the whole fold.
    if value.chars().all(|c| (c as u32) < 0xAD) {
        return value.to_lowercase();
    }
    // Decomposed first, so a Korean or Vietnamese IME's input folds like typed text and every
    // accent comes off as its own mark; recomposed after, so Hangul syllables stay whole.
    let mut folded = String::with_capacity(value.len());
    for c in value.nfd() {
        if is_combining_mark(c) || is_format(c) {
            continue;
        }
        if is_width_variant(c) {
            folded.extend(std::iter::once(c).nfkd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase));
        } else {
            folded.extend(c.to_lowercase());
        }
    }
    folded.nfc().collect()
}

/// Fullwidth Latin and halfwidth kana (the Halfwidth and Fullwidth Forms block) and the
/// ideographic space: what Foundation's `.widthInsensitive` maps.
fn is_width_variant(c: char) -> bool {
    matches!(c, '\u{3000}' | '\u{FF00}'..='\u{FFEF}')
}

/// Unicode's format characters (general category Cf) that turn up in names: soft hyphen,
/// zero-width and directional marks, word joiners and the byte-order mark.
fn is_format(c: char) -> bool {
    matches!(
        c,
        '\u{AD}' | '\u{600}'..='\u{605}' | '\u{61C}' | '\u{6DD}' | '\u{70F}' | '\u{180E}'
            | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206F}' | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}'
    )
}

/// Characters a query may skip over and that end a word: whitespace, `()-./[]`.
pub(crate) fn is_separator(c: char) -> bool {
    matches!(c, '\t' | '\n' | ' ' | '(' | ')' | '-' | '.' | '/' | '[' | ']')
}

/// A name folded once, never per keystroke. Tinycast stores UTF-16 units to index Swift
/// strings cheaply; here they are `char`s, which index just as cheaply and count the same
/// for every name outside the astral planes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SearchText {
    units: Box<[char]>,
    /// Word starts no separator marks, such as a capital after a lowercase letter.
    humps: Box<[u32]>,
    /// `word_starts[i]`: column `i` begins a word (after a separator, or at a hump). Built once
    /// here so the aligner reads a flag where Tinycast searched `humps` per column.
    word_starts: Box<[bool]>,
}

impl SearchText {
    /// `raw` read the way it is typed on a Latin keyboard: another script romanized (`微信` as
    /// `wei xin`), Latin text folded.
    pub fn romanized(raw: &str) -> Self {
        match romanize::latin(raw) {
            Some(latin) => Self::from_parts(latin.chars().collect(), Box::default()),
            None => Self::as_typed(raw),
        }
    }

    /// `raw` folded, in whatever script it is written: compared against the query as typed.
    pub fn as_typed(raw: &str) -> Self {
        Self::from_parts(fold(raw).chars().collect(), humps(raw))
    }

    fn from_parts(units: Box<[char]>, humps: Box<[u32]>) -> Self {
        let mut word_starts = vec![false; units.len()].into_boxed_slice();
        for i in 1..units.len() {
            word_starts[i] = is_separator(units[i - 1]) && !is_separator(units[i]);
        }
        for &h in &humps {
            if let Some(flag) = word_starts.get_mut(h as usize) {
                *flag = true;
            }
        }
        Self { units, humps, word_starts }
    }

    pub fn units(&self) -> &[char] {
        &self.units
    }

    pub(crate) fn word_starts(&self) -> &[bool] {
        &self.word_starts
    }

    pub fn len(&self) -> usize {
        self.units.len()
    }

    pub fn is_empty(&self) -> bool {
        self.units.is_empty()
    }

    /// The folded text as a string, the form frecency terms are stored in.
    pub fn string(&self) -> String {
        self.units.iter().collect()
    }

    /// Two texts as one phrase, so `brew search` reaches `Search` under `Brew`.
    pub fn joined(&self, other: &SearchText) -> SearchText {
        let units = self.units.iter().copied().chain(std::iter::once(' ')).chain(other.units.iter().copied()).collect();
        let offset = self.units.len() as u32 + 1;
        let humps = self.humps.iter().copied().chain(other.humps.iter().map(|h| h + offset)).collect();
        Self::from_parts(units, humps)
    }
}

/// ASCII only: its fold keeps every index, where a non-ASCII fold can shift them.
fn humps(raw: &str) -> Box<[u32]> {
    let mut humps = Vec::new();
    let (mut before_previous, mut previous) = (0u8, 0u8);
    for (offset, byte) in raw.bytes().enumerate() {
        if !byte.is_ascii() {
            return Box::default();
        }
        let offset = offset as u32;
        match (before_previous, previous, byte) {
            (_, b'a'..=b'z', b'A'..=b'Z') | (_, b'0'..=b'9', b'a'..=b'z' | b'A'..=b'Z') => humps.push(offset),
            // The capital before this lowercase letter ends an acronym and starts a word.
            (b'A'..=b'Z', b'A'..=b'Z', b'a'..=b'z') => humps.push(offset - 1),
            _ => {}
        }
        (before_previous, previous) = (previous, byte);
    }
    humps.into_boxed_slice()
}
