//! Every reading of some tokens: the core grammar plus every phrase, found by trying each split
//! of each span once (memoized per rule and span, as a chart parser does). Queries are short,
//! so this stays well under a millisecond; each span keeps at most [`CAP`] readings.
//!
//! Precedence, loosest first: `let` / `if` / lambdas / phrases, `to`, `or`, `and`, `not`,
//! comparisons, `+ -`, `* / mod`, implicit multiplication (`5 m`, tighter than `/`, so
//! `100 km / 2 h` is 50 km/h), unary minus, `^` (right to left, so `-3 ^ 2` is -9), calls, then
//! atoms.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use crate::ast::{BinOp, Expr, MomentLit};
use crate::grammar::{Part, Phrase};
use crate::lex::{KEYWORDS, Tok, Token};

/// The most readings one span keeps.
const CAP: usize = 24;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Rule {
    Expr,
    Phrase,
    Conv,
    Or,
    And,
    Not,
    Cmp,
    Sum,
    Prod,
    Imp,
    Unary,
    Pow,
    Post,
    Atom,
}

type Readings = Rc<Vec<Arc<Expr>>>;

pub struct Parser<'a> {
    toks: &'a [Token],
    phrases: &'a [Phrase],
    memo: HashMap<(Rule, usize, usize), Readings>,
}

/// Every reading of `toks` as one expression, in the order found (phrases first).
pub fn readings(toks: &[Token], phrases: &[Phrase]) -> Vec<Arc<Expr>> {
    if toks.is_empty() {
        return Vec::new();
    }
    let mut p = Parser { toks, phrases, memo: HashMap::new() };
    p.get(Rule::Expr, 0, toks.len()).as_ref().clone()
}

/// The tokens `i..j` written back out as typed (spacing included), for labels and hole texts.
pub fn span_text(toks: &[Token], i: usize, j: usize) -> String {
    let mut out = String::new();
    for (k, t) in toks[i..j].iter().enumerate() {
        if k > 0 && t.spaced {
            out.push(' ');
        }
        out.push_str(&t.text);
    }
    out
}

fn month(word: &str) -> Option<i8> {
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let w = word.to_lowercase();
    if w.len() < 3 {
        return None;
    }
    const FULL: [&str; 12] = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
    (0..12).find(|&k| w == MONTHS[k] || w == FULL[k] || (k == 8 && w == "sept")).map(|k| k as i8 + 1)
}

impl<'a> Parser<'a> {
    fn get(&mut self, rule: Rule, i: usize, j: usize) -> Readings {
        if i >= j {
            return Rc::new(Vec::new());
        }
        if let Some(r) = self.memo.get(&(rule, i, j)) {
            return r.clone();
        }
        self.memo.insert((rule, i, j), Rc::new(Vec::new()));
        let mut out = Vec::new();
        self.compute(rule, i, j, &mut out);
        out.truncate(CAP);
        let r = Rc::new(out);
        self.memo.insert((rule, i, j), r.clone());
        r
    }

    fn t(&self, k: usize) -> Option<&Token> {
        self.toks.get(k)
    }

    fn sym(&self, k: usize, s: &str) -> bool {
        self.t(k).is_some_and(|t| t.is_sym(s))
    }

    fn kw(&self, k: usize, s: &str) -> bool {
        self.t(k).is_some_and(|t| t.is_keyword(s))
    }

    /// A word that can be a name.
    fn name_word(&self, k: usize) -> bool {
        self.t(k).is_some_and(|t| t.is_word() && !KEYWORDS.contains(&t.lower.as_str()))
    }

    /// The positions of depth-0 `sep` tokens between `i` and `j`.
    fn splits(&self, i: usize, j: usize, sep: &str) -> Vec<usize> {
        let mut depth = 0i32;
        let mut out = Vec::new();
        for k in i..j {
            let t = &self.toks[k];
            if t.is_sym("(") || t.is_sym("[") {
                depth += 1;
            } else if t.is_sym(")") || t.is_sym("]") {
                depth -= 1;
            } else if depth == 0 && t.is_sym(sep) {
                out.push(k);
            }
        }
        out
    }

    fn binary(&mut self, out: &mut Vec<Arc<Expr>>, (i, j): (usize, usize), lo: Rule, hi: Rule, ops: &[(&str, BinOp)]) {
        for k in i + 1..j.saturating_sub(1) {
            let Some(op) = ops.iter().find(|(s, _)| self.sym(k, s)).map(|(_, op)| *op) else { continue };
            let left = self.get(lo, i, k);
            if left.is_empty() {
                continue;
            }
            let right = self.get(hi, k + 1, j);
            for a in left.iter() {
                for b in right.iter() {
                    if out.len() >= CAP {
                        return;
                    }
                    out.push(Arc::new(Expr::Binary(op, a.clone(), b.clone())));
                }
            }
        }
    }

    fn compute(&mut self, rule: Rule, i: usize, j: usize, out: &mut Vec<Arc<Expr>>) {
        match rule {
            Rule::Expr => {
                out.extend(self.get(Rule::Phrase, i, j).iter().cloned());
                self.special(i, j, out);
                out.extend(self.get(Rule::Conv, i, j).iter().cloned());
            }
            Rule::Phrase => self.phrases(i, j, out),
            Rule::Conv => {
                out.extend(self.get(Rule::Or, i, j).iter().cloned());
                for k in i + 1..j.saturating_sub(1) {
                    if !self.kw(k, "to") {
                        continue;
                    }
                    let mut left: Vec<Arc<Expr>> = self.get(Rule::Phrase, i, k).as_ref().clone();
                    left.extend(self.get(Rule::Conv, i, k).iter().cloned());
                    let right = self.get(Rule::Or, k + 1, j);
                    let label: Arc<str> = span_text(self.toks, k + 1, j).into();
                    for a in &left {
                        for b in right.iter() {
                            if out.len() < CAP {
                                out.push(Arc::new(Expr::To(a.clone(), b.clone(), label.clone())));
                            }
                        }
                    }
                }
            }
            Rule::Or => {
                out.extend(self.get(Rule::And, i, j).iter().cloned());
                self.keyword_binary(out, (i, j), Rule::Or, Rule::And, "or", BinOp::Or);
            }
            Rule::And => {
                out.extend(self.get(Rule::Not, i, j).iter().cloned());
                self.keyword_binary(out, (i, j), Rule::And, Rule::Not, "and", BinOp::And);
            }
            Rule::Not => {
                if self.kw(i, "not") {
                    out.extend(self.get(Rule::Not, i + 1, j).iter().map(|e| Arc::new(Expr::Not(e.clone()))));
                }
                out.extend(self.get(Rule::Cmp, i, j).iter().cloned());
            }
            Rule::Cmp => {
                out.extend(self.get(Rule::Sum, i, j).iter().cloned());
                let ops = [("==", BinOp::Eq), ("!=", BinOp::Ne), ("<=", BinOp::Le), (">=", BinOp::Ge), ("<", BinOp::Lt), (">", BinOp::Gt)];
                self.binary(out, (i, j), Rule::Sum, Rule::Sum, &ops);
            }
            Rule::Sum => {
                out.extend(self.get(Rule::Prod, i, j).iter().cloned());
                self.binary(out, (i, j), Rule::Sum, Rule::Prod, &[("+", BinOp::Add), ("-", BinOp::Sub)]);
            }
            Rule::Prod => {
                out.extend(self.get(Rule::Imp, i, j).iter().cloned());
                self.binary(out, (i, j), Rule::Prod, Rule::Imp, &[("*", BinOp::Mul), ("/", BinOp::Div), ("mod", BinOp::Mod)]);
            }
            Rule::Imp => {
                out.extend(self.get(Rule::Unary, i, j).iter().cloned());
                // Implicit multiplication: a name follows (`5 m`, `2 cups`, `3 kg m`).
                for k in i + 1..j {
                    if !self.name_word(k) {
                        continue;
                    }
                    let left = self.get(Rule::Imp, i, k);
                    if left.is_empty() {
                        continue;
                    }
                    let right = self.get(Rule::Pow, k, j);
                    for a in left.iter() {
                        for b in right.iter() {
                            if out.len() < CAP {
                                out.push(Arc::new(Expr::Implicit(a.clone(), b.clone())));
                            }
                        }
                    }
                }
            }
            Rule::Unary => {
                if self.sym(i, "-") {
                    out.extend(self.get(Rule::Unary, i + 1, j).iter().map(|e| Arc::new(Expr::Neg(e.clone()))));
                }
                out.extend(self.get(Rule::Pow, i, j).iter().cloned());
            }
            Rule::Pow => {
                out.extend(self.get(Rule::Post, i, j).iter().cloned());
                self.binary(out, (i, j), Rule::Post, Rule::Unary, &[("^", BinOp::Pow)]);
            }
            Rule::Post => {
                out.extend(self.get(Rule::Atom, i, j).iter().cloned());
                if self.sym(j - 1, ")") {
                    for k in i + 1..j - 1 {
                        // `(` at k must close at j - 1.
                        if !self.sym(k, "(") || !self.balanced(k + 1, j - 1) {
                            continue;
                        }
                        let callee = self.get(Rule::Post, i, k);
                        if callee.is_empty() {
                            continue;
                        }
                        for args in self.args(k + 1, j - 1) {
                            for f in callee.iter() {
                                if out.len() < CAP {
                                    out.push(Arc::new(Expr::Call(f.clone(), args.clone())));
                                }
                            }
                        }
                    }
                }
            }
            Rule::Atom => self.atom(i, j, out),
        }
    }

    fn keyword_binary(&mut self, out: &mut Vec<Arc<Expr>>, (i, j): (usize, usize), lo: Rule, hi: Rule, word: &str, op: BinOp) {
        for k in i + 1..j.saturating_sub(1) {
            if !self.kw(k, word) {
                continue;
            }
            let left = self.get(lo, i, k);
            let right = self.get(hi, k + 1, j);
            for a in left.iter() {
                for b in right.iter() {
                    if out.len() < CAP {
                        out.push(Arc::new(Expr::Binary(op, a.clone(), b.clone())));
                    }
                }
            }
        }
    }

    /// Whether brackets between `i` and `j` balance (never closing below zero).
    fn balanced(&self, i: usize, j: usize) -> bool {
        let mut depth = 0i32;
        for k in i..j {
            if self.sym(k, "(") || self.sym(k, "[") {
                depth += 1;
            } else if self.sym(k, ")") || self.sym(k, "]") {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
        }
        depth == 0
    }

    /// The readings of a comma-separated list between `i` and `j` (each combination, capped).
    fn args(&mut self, i: usize, j: usize) -> Vec<Vec<Arc<Expr>>> {
        if i == j {
            return vec![Vec::new()];
        }
        let mut bounds = vec![i];
        for k in self.splits(i, j, ",") {
            bounds.push(k + 1);
        }
        let ends: Vec<usize> = self.splits(i, j, ",").into_iter().chain([j]).collect();
        let mut combos: Vec<Vec<Arc<Expr>>> = vec![Vec::new()];
        for (a, b) in bounds.into_iter().zip(ends) {
            let rs = self.get(Rule::Expr, a, b);
            let mut next = Vec::new();
            for c in &combos {
                for r in rs.iter() {
                    if next.len() < CAP {
                        let mut c2 = c.clone();
                        c2.push(r.clone());
                        next.push(c2);
                    }
                }
            }
            combos = next;
        }
        combos
    }

    fn special(&mut self, i: usize, j: usize, out: &mut Vec<Arc<Expr>>) {
        // let x = v; body
        if self.kw(i, "let") && self.name_word(i + 1) && self.sym(i + 2, "=") {
            let name: Arc<str> = self.toks[i + 1].text.as_str().into();
            for k in self.splits(i + 3, j, ";") {
                let vs = self.get(Rule::Expr, i + 3, k);
                let bs = self.get(Rule::Expr, k + 1, j);
                for v in vs.iter() {
                    for b in bs.iter() {
                        out.push(Arc::new(Expr::Let(name.clone(), v.clone(), b.clone())));
                    }
                }
            }
        }
        // if c then a else b
        if self.kw(i, "if") {
            for t in i + 2..j {
                if !self.kw(t, "then") {
                    continue;
                }
                for e in t + 2..j {
                    if !self.kw(e, "else") {
                        continue;
                    }
                    let cs = self.get(Rule::Expr, i + 1, t);
                    let as_ = self.get(Rule::Expr, t + 1, e);
                    let bs = self.get(Rule::Expr, e + 1, j);
                    for c in cs.iter() {
                        for a in as_.iter() {
                            for b in bs.iter() {
                                if out.len() < CAP {
                                    out.push(Arc::new(Expr::If(c.clone(), a.clone(), b.clone())));
                                }
                            }
                        }
                    }
                }
            }
        }
        // x => body, (a, b) => body
        let params_end = if self.name_word(i) && self.sym(i + 1, "=>") {
            Some((vec![self.toks[i].text.as_str().into()], i + 2))
        } else if self.sym(i, "(") {
            let close = (i + 1..j).find(|&k| self.sym(k, ")"));
            close.filter(|&c| self.sym(c + 1, "=>")).and_then(|c| {
                let mut ps: Vec<Arc<str>> = Vec::new();
                for (n, k) in (i + 1..c).enumerate() {
                    let ok = if n % 2 == 0 { self.name_word(k) } else { self.sym(k, ",") };
                    if !ok {
                        return None;
                    }
                    if n % 2 == 0 {
                        ps.push(self.toks[k].text.as_str().into());
                    }
                }
                Some((ps, c + 2))
            })
        } else {
            None
        };
        if let Some((params, start)) = params_end {
            for b in self.get(Rule::Expr, start, j).iter() {
                out.push(Arc::new(Expr::Lambda(params.clone(), b.clone())));
            }
        }
    }

    fn atom(&mut self, i: usize, j: usize, out: &mut Vec<Arc<Expr>>) {
        let n = j - i;
        if n == 1 {
            let t = &self.toks[i];
            match &t.tok {
                Tok::Num(v) => out.push(Arc::new(Expr::Num(v.clone()))),
                Tok::Str(s) => out.push(Arc::new(Expr::Text(s.clone()))),
                Tok::Date { y, m, d } => out.push(Arc::new(Expr::Moment(MomentLit::Date { year: Some(*y), month: *m, day: *d }))),
                Tok::Clock { h, m, s } => out.push(Arc::new(Expr::Moment(MomentLit::Clock { h: *h, m: *m, s: *s }))),
                Tok::Word if t.lower == "true" || t.lower == "false" => out.push(Arc::new(Expr::Bool(t.lower == "true"))),
                Tok::Word if self.name_word(i) => out.push(Arc::new(Expr::Name { text: t.text.as_str().into(), pos: i })),
                _ => {}
            }
            return;
        }
        // `3 pm`
        if n == 2
            && let (Tok::Num(v), Some(w)) = (&self.toks[i].tok, self.t(i + 1))
            && (w.lower == "am" || w.lower == "pm")
            && let Some(h) = v.small_int().filter(|h| (1..=12).contains(h))
        {
            let h = if w.lower == "pm" { h % 12 + 12 } else { h % 12 };
            out.push(Arc::new(Expr::Moment(MomentLit::Clock { h: h as i8, m: 0, s: 0 })));
        }
        // `25 dec`, `25 dec 2026`, `dec 25`, `dec 25 2026`
        if n == 2 || n == 3 {
            let day_of = |t: &Token| match &t.tok {
                Tok::Num(v) => v.small_int().filter(|d| (1..=31).contains(d)).map(|d| d as i8),
                _ => None,
            };
            let year = if n == 3 {
                match &self.toks[i + 2].tok {
                    Tok::Num(v) => v.small_int().filter(|y| (1..=9999).contains(y)).map(|y| Some(y as i16)),
                    _ => None,
                }
            } else {
                Some(None)
            };
            if let Some(year) = year {
                let (a, b) = (&self.toks[i], &self.toks[i + 1]);
                let found = match (day_of(a), month(&b.text)) {
                    (Some(d), Some(m)) if b.is_word() => Some((m, d)),
                    _ => match (month(&a.text), day_of(b)) {
                        (Some(m), Some(d)) if a.is_word() => Some((m, d)),
                        _ => None,
                    },
                };
                if let Some((month, day)) = found {
                    out.push(Arc::new(Expr::Moment(MomentLit::Date { year, month, day })));
                }
            }
        }
        if self.sym(i, "(") && self.sym(j - 1, ")") && self.balanced(i + 1, j - 1) {
            out.extend(self.get(Rule::Expr, i + 1, j - 1).iter().cloned());
        }
        if self.sym(i, "[") && self.sym(j - 1, "]") && self.balanced(i + 1, j - 1) {
            for items in self.args(i + 1, j - 1) {
                out.push(Arc::new(Expr::List(items)));
            }
        }
    }

    fn phrases(&mut self, i: usize, j: usize, out: &mut Vec<Arc<Expr>>) {
        for id in 0..self.phrases.len() {
            let parts = self.phrases[id].parts.clone();
            let mut holes = Vec::new();
            self.match_parts(id, &parts, 0, i, j, &mut holes, out);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn match_parts(&mut self, id: usize, parts: &[Part], pi: usize, ti: usize, j: usize, holes: &mut Vec<(Arc<Expr>, Arc<str>)>, out: &mut Vec<Arc<Expr>>) {
        if out.len() >= CAP {
            return;
        }
        let Some(part) = parts.get(pi) else {
            if ti == j {
                out.push(Arc::new(Expr::Phrase { id, holes: holes.clone() }));
            }
            return;
        };
        match part {
            Part::Word(w) => {
                if ti < j && self.toks[ti].lower == *w {
                    self.match_parts(id, parts, pi + 1, ti + 1, j, holes, out);
                }
            }
            Part::Hole { .. } => {
                // The words left in the pattern each need a token.
                let words_left = parts[pi + 1..].iter().filter(|p| matches!(p, Part::Word(_))).count();
                for te in ti + 1..=j.saturating_sub(words_left) {
                    // The next word must be where the hole ends.
                    if let Some(Part::Word(w)) = parts.get(pi + 1)
                        && (te >= j || self.toks[te].lower != *w)
                    {
                        continue;
                    }
                    let text: Arc<str> = span_text(self.toks, ti, te).into();
                    for r in self.get(Rule::Expr, ti, te).iter() {
                        holes.push((r.clone(), text.clone()));
                        self.match_parts(id, parts, pi + 1, te, j, holes, out);
                        holes.pop();
                    }
                }
            }
        }
    }
}
