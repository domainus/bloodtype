//! Text to tokens. Spoken operators (`plus`, `times`, `divided by`, `to the power of`,
//! `squared`) become the symbol they spell here, after an operand only, as Tinycast's tokenizer
//! does (`Tinycast/Features/Calculator/Model/CalcOperator.swift`): then they take the ordinary
//! precedence, and no phrase has to define them.

use crate::num::Num;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Num(Num),
    /// A name, a keyword or a phrase word.
    Word,
    /// An operator or punctuation (`+`, `=>`, `(`, `mod`).
    Sym,
    Str(String),
    /// `2026-12-25`.
    Date { y: i16, m: i8, d: i8 },
    /// `15:00`, `9:30:15`, `10pm`, `9:30am`.
    Clock { h: i8, m: i8, s: i8 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub tok: Tok,
    /// As typed (a symbol in its canonical spelling).
    pub text: String,
    /// Lowercased, for matching phrase words and keywords.
    pub lower: String,
    /// Whether space came before it in the query, so a span can be written back as typed.
    pub spaced: bool,
}

impl Token {
    fn new(tok: Tok, text: impl Into<String>) -> Token {
        let text = text.into();
        Token { lower: text.to_lowercase(), tok, text, spaced: false }
    }

    pub fn is_sym(&self, s: &str) -> bool {
        self.tok == Tok::Sym && self.text == s
    }

    pub fn is_word(&self) -> bool {
        self.tok == Tok::Word
    }

    pub fn is_keyword(&self, k: &str) -> bool {
        self.tok == Tok::Word && self.lower == k
    }
}

/// Words the core language reserves: never names.
pub const KEYWORDS: [&str; 10] = ["to", "let", "if", "then", "else", "and", "or", "not", "true", "false"];

const SYMS: [&str; 22] = ["=>", "==", "!=", "<=", ">=", "**", "+", "-", "*", "/", "^", "(", ")", "[", "]", ",", "=", "<", ">", ";", "×", "÷"];

fn starts_word(c: char) -> bool {
    c.is_alphabetic() || matches!(c, '_' | '°' | '$' | '€' | '£' | '¥' | '%' | 'µ' | '′' | '″' | 'Ω')
}

fn in_word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '°' | '′' | '″')
}

/// Splits `text` into tokens, or says where it can't.
pub fn tokenize(text: &str) -> Result<Vec<Token>, String> {
    let cs: Vec<char> = text.chars().collect();
    let mut out: Vec<Token> = Vec::new();
    let mut i = 0;
    let mut spaced = false;
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() {
            i += 1;
            spaced = true;
            continue;
        }
        let before = out.len();
        let mark = |out: &mut Vec<Token>, spaced: &mut bool| {
            if let Some(t) = out.get_mut(before) {
                t.spaced = *spaced;
            }
            *spaced = false;
        };
        if c == '"' || c == '“' {
            let mut s = String::new();
            i += 1;
            while i < cs.len() && cs[i] != '"' && cs[i] != '”' {
                if cs[i] == '\\' && i + 1 < cs.len() {
                    i += 1;
                }
                s.push(cs[i]);
                i += 1;
            }
            if i >= cs.len() {
                return Err("unfinished text".into());
            }
            i += 1;
            out.push(Token::new(Tok::Str(s.clone()), format!("\"{s}\"")));
            mark(&mut out, &mut spaced);
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && cs.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let (tok, len) = number(&cs[i..]);
            let text: String = cs[i..i + len].iter().collect();
            out.push(Token::new(tok, text));
            i += len;
            mark(&mut out, &mut spaced);
            continue;
        }
        // A currency sign written before its amount (`$5`, `€2.50`) reads as the amount then the
        // sign (`5 $`), so a plugin that names `$` gets `$5 + $5` with no phrase.
        if matches!(c, '$' | '€' | '£' | '¥') && cs.get(i + 1).is_some_and(char::is_ascii_digit) {
            let (tok, len) = number(&cs[i + 1..]);
            if matches!(tok, Tok::Num(_)) {
                let text: String = cs[i + 1..i + 1 + len].iter().collect();
                out.push(Token::new(tok, text));
                mark(&mut out, &mut spaced);
                let mut sign = Token::new(Tok::Word, c.to_string());
                sign.spaced = true;
                out.push(sign);
                i += 1 + len;
                continue;
            }
        }
        if starts_word(c) {
            let start = i;
            i += 1;
            // `%` and currency signs stand alone (`10%`, `$`); `°` leads a word (`°C`).
            if !matches!(c, '%' | '$' | '€' | '£' | '¥') {
                while i < cs.len() && in_word(cs[i]) {
                    i += 1;
                }
            }
            out.push(Token::new(Tok::Word, cs[start..i].iter().collect::<String>()));
            mark(&mut out, &mut spaced);
            continue;
        }
        let rest: String = cs[i..cs.len().min(i + 2)].iter().collect();
        let Some(sym) = SYMS.iter().find(|s| rest.starts_with(**s)) else {
            return Err(format!("can't read “{c}”"));
        };
        i += sym.chars().count();
        let canon = match *sym {
            "×" => "*",
            "÷" => "/",
            "**" => "^",
            s => s,
        };
        out.push(Token::new(Tok::Sym, canon));
        mark(&mut out, &mut spaced);
    }
    Ok(spoken(out))
}

/// Reads a number, date or clock at the start of `cs`; returns it and how many chars it took.
fn number(cs: &[char]) -> (Tok, usize) {
    let s: String = cs.iter().take(32).collect();
    let digits = |from: usize| cs[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    // A date: four digits, two, two.
    let d4 = digits(0);
    if d4 == 4 && cs.get(4) == Some(&'-') && digits(5) == 2 && cs.get(7) == Some(&'-') && digits(8) == 2 && !cs.get(10).is_some_and(char::is_ascii_digit) {
        let y = s[0..4].parse().unwrap_or(0);
        let m = s[5..7].parse().unwrap_or(0);
        let d = s[8..10].parse().unwrap_or(0);
        return (Tok::Date { y, m, d }, 10);
    }
    // A clock: one or two digits, `:`, two digits, maybe `:ss`, maybe am/pm.
    if (1..=2).contains(&d4) && cs.get(d4) == Some(&':') && digits(d4 + 1) == 2 {
        let h: i8 = s[..d4].parse().unwrap_or(0);
        let m: i8 = s[d4 + 1..d4 + 3].parse().unwrap_or(0);
        let mut len = d4 + 3;
        let mut sec = 0;
        if cs.get(len) == Some(&':') && digits(len + 1) == 2 {
            sec = s[len + 1..len + 3].parse().unwrap_or(0);
            len += 3;
        }
        let (h, extra) = meridiem(cs, len, h);
        return (Tok::Clock { h, m, s: sec }, len + extra);
    }
    // A bare hour with am/pm stuck to it (`10pm`).
    if (1..=2).contains(&d4) {
        let (h, extra) = meridiem(cs, d4, s[..d4].parse().unwrap_or(0));
        if extra > 0 {
            return (Tok::Clock { h, m: 0, s: 0 }, d4 + extra);
        }
    }
    // Radix literals.
    if cs[0] == '0' && cs.len() > 2 {
        let radix = match cs[1] {
            'x' | 'X' => 16,
            'b' | 'B' => 2,
            'o' | 'O' => 8,
            _ => 0,
        };
        if radix > 0 {
            let n = cs[2..].iter().take_while(|c| c.is_digit(radix) || **c == '_').count();
            if n > 0 {
                let ds: String = cs[2..2 + n].iter().collect();
                if let Some(v) = Num::parse_radix(&ds, radix) {
                    return (Tok::Num(v), 2 + n);
                }
            }
        }
    }
    let mut len = 0;
    while len < cs.len() && (cs[len].is_ascii_digit() || cs[len] == '_') {
        len += 1;
    }
    if cs.get(len) == Some(&'.') && cs.get(len + 1).is_some_and(char::is_ascii_digit) {
        len += 1;
        while len < cs.len() && (cs[len].is_ascii_digit() || cs[len] == '_') {
            len += 1;
        }
    }
    if matches!(cs.get(len), Some('e' | 'E')) {
        let sign = usize::from(matches!(cs.get(len + 1), Some('+' | '-')));
        if cs.get(len + 1 + sign).is_some_and(char::is_ascii_digit) {
            len += 1 + sign;
            while len < cs.len() && cs[len].is_ascii_digit() {
                len += 1;
            }
        }
    }
    let text: String = cs[..len].iter().collect();
    match Num::parse_decimal(&text) {
        Some(n) => (Tok::Num(n), len),
        None => (Tok::Word, len),
    }
}

/// `am` / `pm` (also `a.m.`) right after a clock: the 24-hour hour and the chars it took.
fn meridiem(cs: &[char], at: usize, h: i8) -> (i8, usize) {
    let word: String = cs[at..].iter().take(4).collect::<String>().to_lowercase();
    let (pm, len) = if word.starts_with("am") {
        (false, 2)
    } else if word.starts_with("pm") {
        (true, 2)
    } else if word.starts_with("a.m.") {
        (false, 4)
    } else if word.starts_with("p.m.") {
        (true, 4)
    } else {
        return (h, 0);
    };
    if cs.get(at + len).is_some_and(|c| c.is_alphanumeric()) || !(1..=12).contains(&h) {
        return (h, 0);
    }
    (if pm { h % 12 + 12 } else { h % 12 }, len)
}

/// Whether a token ends an operand, so a spoken operator after it is an operator.
fn ends_operand(t: &Token) -> bool {
    match &t.tok {
        Tok::Num(_) | Tok::Str(_) | Tok::Date { .. } | Tok::Clock { .. } => true,
        Tok::Word => !KEYWORDS.contains(&t.lower.as_str()),
        Tok::Sym => t.text == ")" || t.text == "]",
    }
}

/// The spoken operators, longest first: the words, and the symbols they become.
const SPOKEN: [(&[&str], &[&str]); 12] = [
    (&["to", "the", "power", "of"], &["^"]),
    (&["raised", "to"], &["^"]),
    (&["multiplied", "by"], &["*"]),
    (&["divided", "by"], &["/"]),
    (&["plus"], &["+"]),
    (&["minus"], &["-"]),
    (&["times"], &["*"]),
    (&["power"], &["^"]),
    (&["mod"], &["mod"]),
    (&["modulo"], &["mod"]),
    (&["squared"], &["^", "2"]),
    (&["cubed"], &["^", "3"]),
];

fn spoken(toks: Vec<Token>) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::with_capacity(toks.len());
    let mut i = 0;
    'next: while i < toks.len() {
        if toks[i].is_word() && out.last().is_some_and(ends_operand) {
            for (words, syms) in SPOKEN {
                let fits = words.iter().enumerate().all(|(k, w)| toks.get(i + k).is_some_and(|t| t.is_word() && t.lower == *w));
                if fits {
                    for s in syms {
                        let tok = match s.parse::<i64>() {
                            Ok(n) => Tok::Num(Num::int(n)),
                            Err(_) => Tok::Sym,
                        };
                        let mut t = Token::new(tok, *s);
                        t.spaced = toks[i].spaced;
                        out.push(t);
                    }
                    i += words.len();
                    continue 'next;
                }
            }
        }
        // `percent` is `%`.
        if toks[i].is_word() && (toks[i].lower == "percent" || toks[i].lower == "pct") {
            let mut t = Token::new(Tok::Word, "%");
            t.spaced = toks[i].spaced;
            out.push(t);
            i += 1;
            continue;
        }
        out.push(toks[i].clone());
        i += 1;
    }
    out
}
