//! What a name in another script gets typed as: `微信` as `wei xin`, `Яндекс` as `yandeks`.
//!
//! Ports `Tinycast/Features/Launcher/Model/ScriptRomanization.swift`. Tinycast routes each
//! script to an ICU transform, which Rust has no small equivalent of; `any_ascii` covers the
//! same scripts from a static table, and the kana and Han rules below put back what ICU's
//! transforms do that a per-character table can't (syllable spacing, `kya`, doubled consonants).

use crate::text::fold;

/// The scripts worth their own rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Script {
    Han,
    Japanese,
    Hangul,
    Cyrillic,
    Other,
}

/// Words one space apart, folded; `None` when the name is Latin already.
pub(crate) fn latin(name: &str) -> Option<String> {
    let reading = match script(name)? {
        Script::Han => han(name),
        // Only the kana romanize: a table would read the kanji as Mandarin, which is a wrong word.
        Script::Japanese => kana(name.chars().filter(|&c| !in_ranges(HAN, c))),
        Script::Hangul | Script::Other => name.chars().map(transliterate).collect(),
        Script::Cyrillic => cyrillic(name),
    };
    let spaced = reading.split_whitespace().collect::<Vec<_>>().join(" ");
    let folded = fold(&spaced);
    (!folded.is_empty() && folded != fold(name)).then_some(folded)
}

/// The first script with a rule of its own, kana before Han so a Japanese title routes right.
fn script(name: &str) -> Option<Script> {
    let (mut han, mut hangul, mut cyrillic, mut other) = (false, false, false, false);
    for c in name.chars() {
        if in_ranges(KANA, c) {
            return Some(Script::Japanese);
        }
        if in_ranges(HAN, c) {
            han = true;
        } else if in_ranges(HANGUL, c) {
            hangul = true;
        } else if in_ranges(CYRILLIC, c) {
            cyrillic = true;
        } else if c as u32 > 0x24F && c.is_alphabetic() {
            other = true;
        }
    }
    [(han, Script::Han), (hangul, Script::Hangul), (cyrillic, Script::Cyrillic), (other, Script::Other)]
        .into_iter()
        .find_map(|(seen, script)| seen.then_some(script))
}

/// Letters to their Latin reading; everything else (digits, punctuation, emoji) as it is, so
/// an emoji never turns into a `:smile:` word the user didn't type.
fn transliterate(c: char) -> String {
    if c.is_ascii() || !c.is_alphabetic() { c.to_string() } else { any_ascii::any_ascii_char(c).to_owned() }
}

/// One syllable per character, spaced, as ICU's Mandarin-Latin transform writes pinyin.
fn han(name: &str) -> String {
    let mut out = String::with_capacity(name.len() * 3);
    for c in name.chars() {
        if in_ranges(HAN, c) {
            out.push(' ');
            out.push_str(any_ascii::any_ascii_char(c));
            out.push(' ');
        } else {
            out.push_str(&transliterate(c));
        }
    }
    out
}

/// Hepburn-style kana: `きょう` is `kyou`, not `kiyou`; `ッ` doubles the next consonant.
fn kana(chars: impl Iterator<Item = char>) -> String {
    let mut out = String::new();
    let mut double_next = false;
    for c in chars {
        match c {
            'っ' | 'ッ' => double_next = true,
            // A long vowel mark lengthens the vowel; typed queries leave it out.
            'ー' => {}
            'ゃ' | 'ゅ' | 'ょ' | 'ャ' | 'ュ' | 'ョ' if out.ends_with('i') => {
                out.pop();
                let vowel = match c {
                    'ゃ' | 'ャ' => 'a',
                    'ゅ' | 'ュ' => 'u',
                    _ => 'o',
                };
                // `sh`, `ch` and `j` already carry the glide: `sha`, not `shya`.
                if !(out.ends_with("sh") || out.ends_with("ch") || out.ends_with('j')) {
                    out.push('y');
                }
                out.push(vowel);
            }
            _ => {
                let reading = transliterate(c).to_lowercase();
                if std::mem::take(&mut double_next)
                    && let Some(first) = reading.chars().next().filter(|f| f.is_ascii_alphabetic() && !"aeiou".contains(*f))
                {
                    out.push(first);
                }
                out.push_str(&reading);
            }
        }
    }
    out
}

/// A plain table, not a scholarly transliteration: `Яндекс` is `yandeks`, as users type it.
fn cyrillic(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars().flat_map(char::to_lowercase) {
        if let Some(latin) = cyrillic_latin(c) {
            out.push_str(latin);
        } else if c.is_alphanumeric() {
            out.push(c);
        } else {
            out.push(' ');
        }
    }
    out
}

fn cyrillic_latin(c: char) -> Option<&'static str> {
    Some(match c {
        'а' => "a", 'б' => "b", 'в' => "v", 'г' | 'ґ' => "g", 'д' => "d", 'е' => "e", 'ё' => "yo",
        'є' => "ye", 'ж' => "zh", 'з' => "z", 'и' | 'і' => "i", 'ї' => "yi", 'й' => "y", 'к' => "k",
        'л' => "l", 'м' => "m", 'н' => "n", 'о' => "o", 'п' => "p", 'р' => "r", 'с' => "s", 'т' => "t",
        'у' | 'ў' => "u", 'ф' => "f", 'х' => "kh", 'ц' => "ts", 'ч' => "ch", 'ш' => "sh", 'щ' => "shch",
        'ъ' | 'ь' => "", 'ы' => "y", 'э' => "e", 'ю' => "yu", 'я' => "ya",
        _ => return None,
    })
}

type Ranges = &'static [(u32, u32)];

const HAN: Ranges = &[(0x3400, 0x4DBF), (0x4E00, 0x9FFF), (0xF900, 0xFAFF)];
const KANA: Ranges = &[(0x3040, 0x309F), (0x30A0, 0x30FF), (0x31F0, 0x31FF)];
const HANGUL: Ranges = &[(0x1100, 0x11FF), (0x3130, 0x318F), (0xA960, 0xA97F), (0xAC00, 0xD7AF)];
const CYRILLIC: Ranges = &[(0x0400, 0x052F)];

fn in_ranges(ranges: Ranges, c: char) -> bool {
    let c = c as u32;
    ranges.iter().any(|&(lo, hi)| (lo..=hi).contains(&c))
}
