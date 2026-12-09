//! One reading of some tokens: the tree the evaluator walks.

use std::sync::Arc;

use crate::num::Num;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

impl BinOp {
    pub fn symbol(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Mod => "mod",
            BinOp::Pow => "^",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::And => "and",
            BinOp::Or => "or",
        }
    }
}

/// A date or clock written in the query, resolved against the clock when evaluated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MomentLit {
    /// A day; `year` missing means the nearest such day to today.
    Date { year: Option<i16>, month: i8, day: i8 },
    /// A clock time today.
    Clock { h: i8, m: i8, s: i8 },
}

#[derive(Clone, Debug)]
pub enum Expr {
    Num(Num),
    Text(String),
    Bool(bool),
    /// A name as typed, and the index of its token in the query (for the display unit rule).
    Name { text: Arc<str>, pos: usize },
    Moment(MomentLit),
    List(Vec<Arc<Expr>>),
    Neg(Arc<Expr>),
    Not(Arc<Expr>),
    Binary(BinOp, Arc<Expr>, Arc<Expr>),
    /// A number or quantity written next to a unit (`5 m`, `2 cups`): multiplication, except that
    /// `n °C` is an absolute temperature.
    Implicit(Arc<Expr>, Arc<Expr>),
    /// `a to b`, with `b` as typed (the label the answer shows).
    To(Arc<Expr>, Arc<Expr>, Arc<str>),
    Call(Arc<Expr>, Vec<Arc<Expr>>),
    Lambda(Vec<Arc<str>>, Arc<Expr>),
    Let(Arc<str>, Arc<Expr>, Arc<Expr>),
    If(Arc<Expr>, Arc<Expr>, Arc<Expr>),
    /// Phrase `id`, with its holes' readings and texts in pattern order.
    Phrase { id: usize, holes: Vec<(Arc<Expr>, Arc<str>)> },
}

impl Expr {
    /// The reading written out with every group in brackets, for `rycast calc --explain`.
    pub fn show(&self, phrases: &[crate::grammar::Phrase]) -> String {
        let s = |e: &Arc<Expr>| e.show(phrases);
        match self {
            Expr::Num(n) => n.fixed(10, false),
            Expr::Text(t) => format!("{t:?}"),
            Expr::Bool(b) => b.to_string(),
            Expr::Name { text, .. } => text.to_string(),
            Expr::Moment(MomentLit::Date { year, month, day }) => match year {
                Some(y) => format!("date({y}, {month}, {day})"),
                None => format!("date({month}, {day})"),
            },
            Expr::Moment(MomentLit::Clock { h, m, s }) => format!("{h:02}:{m:02}:{s:02}"),
            Expr::List(xs) => format!("[{}]", xs.iter().map(s).collect::<Vec<_>>().join(", ")),
            Expr::Neg(e) => format!("-{}", s(e)),
            Expr::Not(e) => format!("not {}", s(e)),
            Expr::Binary(op, a, b) => format!("({} {} {})", s(a), op.symbol(), s(b)),
            Expr::Implicit(a, b) => format!("({} {})", s(a), s(b)),
            Expr::To(a, _, label) => format!("({} to {label})", s(a)),
            Expr::Call(f, args) => format!("{}({})", s(f), args.iter().map(s).collect::<Vec<_>>().join(", ")),
            Expr::Lambda(ps, body) => format!("(({}) => {})", ps.join(", "), s(body)),
            Expr::Let(n, v, body) => format!("(let {n} = {}; {})", s(v), s(body)),
            Expr::If(c, a, b) => format!("(if {} then {} else {})", s(c), s(a), s(b)),
            Expr::Phrase { id, holes } => {
                let p = &phrases[*id];
                let mut hole = holes.iter();
                let parts: Vec<String> = p.parts.iter().map(|part| match part {
                    crate::grammar::Part::Word(w) => w.clone(),
                    crate::grammar::Part::Hole { .. } => format!("{{{}}}", hole.next().map(|(e, _)| s(e)).unwrap_or_default()),
                }).collect();
                format!("⟨{}⟩", parts.join(" "))
            }
        }
    }

    /// Phrase words matched and phrases used, for ranking readings.
    pub fn score(&self, phrases: &[crate::grammar::Phrase]) -> (usize, usize) {
        let mut words = 0;
        let mut count = 0;
        self.walk(&mut |e| {
            if let Expr::Phrase { id, .. } = e {
                count += 1;
                words += phrases[*id].parts.iter().filter(|p| matches!(p, crate::grammar::Part::Word(_))).count();
            }
        });
        (words, count)
    }

    /// Whether the reading does anything: an operator, a phrase, `to` or a call. A number, a
    /// name, a date or `5 m` alone does not, and gets no answer row.
    pub fn does_something(&self) -> bool {
        match self {
            Expr::Num(_) | Expr::Text(_) | Expr::Bool(_) | Expr::Name { .. } | Expr::Moment(_) => false,
            Expr::Neg(e) => e.does_something(),
            Expr::Implicit(a, b) => a.does_something() || b.does_something(),
            _ => true,
        }
    }

    /// Visits every node, the reading's own and its phrase holes'.
    pub fn walk(&self, f: &mut dyn FnMut(&Expr)) {
        f(self);
        match self {
            Expr::Num(_) | Expr::Text(_) | Expr::Bool(_) | Expr::Name { .. } | Expr::Moment(_) => {}
            Expr::List(xs) => xs.iter().for_each(|x| x.walk(f)),
            Expr::Neg(e) | Expr::Not(e) | Expr::Lambda(_, e) => e.walk(f),
            Expr::Binary(_, a, b) | Expr::Implicit(a, b) | Expr::To(a, b, _) | Expr::Let(_, a, b) => {
                a.walk(f);
                b.walk(f);
            }
            Expr::Call(g, args) => {
                g.walk(f);
                args.iter().for_each(|x| x.walk(f));
            }
            Expr::If(c, a, b) => {
                c.walk(f);
                a.walk(f);
                b.walk(f);
            }
            Expr::Phrase { holes, .. } => holes.iter().for_each(|(e, _)| e.walk(f)),
        }
    }
}
