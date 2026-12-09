//! What a plugin hands the calculator (`ctx.AddCalc`), as plain data. The core's own names are
//! written the same way (`core.rs`). Parsed once, where it enters, into these enums.

use serde::Deserialize;

/// One set of names and phrases. A plugin adds a set by id; adding the same id again replaces
/// the whole set (that is how a rate table refreshes).
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetSpec {
    pub id: String,
    /// When the set's data was true (`"2026-12-09"`): shown under every answer that used it.
    #[serde(default)]
    pub as_of: Option<String>,
    #[serde(default)]
    pub names: Vec<NameSpec>,
    #[serde(default)]
    pub phrases: Vec<PhraseSpec>,
}

/// A word bound to one definition.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(try_from = "RawName")]
pub struct NameSpec {
    pub name: String,
    pub aliases: Vec<String>,
    pub def: Def,
}

/// A name as written, before its fields are checked against its `kind`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawName {
    name: String,
    #[serde(default)]
    aliases: Vec<String>,
    kind: Kind,
    dimension: Option<String>,
    value: Option<String>,
    zero: Option<String>,
    prefixes: Option<Prefixes>,
    decimals: Option<u32>,
    params: Option<Vec<ParamSpec>>,
    body: Option<String>,
}

#[derive(Clone, Copy, Deserialize)]
enum Kind {
    BaseUnit,
    Unit,
    Value,
    Function,
}

impl TryFrom<RawName> for NameSpec {
    type Error = String;

    fn try_from(r: RawName) -> Result<NameSpec, String> {
        let n = r.name.clone();
        let need = |field: Option<String>, what: &str| field.ok_or_else(|| format!("“{n}”: this kind needs `{what}`"));
        let unused = |set: bool, what: &str, kind: &str| if set { Err(format!("“{n}”: `{what}` doesn't go with kind {kind}")) } else { Ok(()) };
        let def = match r.kind {
            Kind::BaseUnit => {
                unused(r.value.is_some(), "value", "BaseUnit")?;
                unused(r.zero.is_some(), "zero", "BaseUnit")?;
                unused(r.params.is_some() || r.body.is_some(), "params/body", "BaseUnit")?;
                Def::BaseUnit { dimension: need(r.dimension, "dimension")?, prefixes: r.prefixes.unwrap_or_default(), decimals: r.decimals }
            }
            Kind::Unit => {
                unused(r.dimension.is_some(), "dimension", "Unit")?;
                unused(r.params.is_some() || r.body.is_some(), "params/body", "Unit")?;
                Def::Unit { value: need(r.value, "value")?, prefixes: r.prefixes.unwrap_or_default(), zero: r.zero, decimals: r.decimals }
            }
            Kind::Value => {
                unused(r.dimension.is_some() || r.zero.is_some() || r.prefixes.is_some() || r.decimals.is_some(), "dimension/zero/prefixes/decimals", "Value")?;
                unused(r.params.is_some() || r.body.is_some(), "params/body", "Value")?;
                Def::Value { value: need(r.value, "value")? }
            }
            Kind::Function => {
                unused(r.dimension.is_some() || r.zero.is_some() || r.prefixes.is_some() || r.decimals.is_some() || r.value.is_some(), "dimension/zero/prefixes/decimals/value", "Function")?;
                Def::Function { params: r.params.unwrap_or_default(), body: need(r.body, "body")? }
            }
        };
        Ok(NameSpec { name: r.name, aliases: r.aliases, def })
    }
}

/// What a name means. Exactly one kind.
#[derive(Clone, Debug, PartialEq)]
pub enum Def {
    /// Starts a new dimension (`money`, `pixel`); its value is `1` of that dimension.
    BaseUnit {
        dimension: String,
        prefixes: Prefixes,
        /// Decimals shown for an answer in exactly this dimension (2 for money).
        decimals: Option<u32>,
    },
    /// A unit defined by an expression (`"12 in"`). It may follow a number and `to`.
    Unit {
        value: String,
        prefixes: Prefixes,
        /// Where zero of this unit sits (`"273.15 K"` for °C): `n <unit>` then means an
        /// absolute amount, and `to <unit>` subtracts it.
        zero: Option<String>,
        /// Decimals shown for an answer in exactly this unit, over its dimension's (8 for `btc`
        /// in money's 2).
        decimals: Option<u32>,
    },
    /// A constant, a zone, a list: anything that is not a unit. It can't follow `to`.
    Value { value: String },
    /// A function written in the calculator's language.
    Function { params: Vec<ParamSpec>, body: String },
}

/// Which prefixes a unit takes. Prefixed names are made for it (`km`, `MiB`); a name written
/// out by any plugin wins over a made one.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum Prefixes {
    #[default]
    None,
    /// `T G M k h da d c m µ u n p`.
    Si,
    /// `Ki Mi Gi Ti Pi`, plus the SI ones (for bytes and bits).
    Binary,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ParamSpec {
    pub name: String,
    #[serde(rename = "type", default)]
    pub ty: HoleType,
}

/// A word pattern with typed holes, rewritten to an expression.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhraseSpec {
    /// Words and symbols, with holes written `{name:Type}` (`{p:Number} tip on {x:Any}`).
    pub pattern: String,
    /// The expression the phrase means; the holes are names in it.
    pub body: String,
}

/// The type a hole or a function parameter accepts. A reading whose value has another type is
/// dropped.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum HoleType {
    #[default]
    Any,
    /// A quantity with no dimension.
    Number,
    /// Any quantity, a number included.
    Quantity,
    Moment,
    Period,
    Zone,
    Bool,
    Text,
    List,
    Function,
}

impl HoleType {
    pub fn name(self) -> &'static str {
        match self {
            HoleType::Any => "Any",
            HoleType::Number => "Number",
            HoleType::Quantity => "Quantity",
            HoleType::Moment => "Moment",
            HoleType::Period => "Period",
            HoleType::Zone => "Zone",
            HoleType::Bool => "Bool",
            HoleType::Text => "Text",
            HoleType::List => "List",
            HoleType::Function => "Function",
        }
    }

    pub fn parse(s: &str) -> Option<HoleType> {
        Some(match s {
            "Any" => HoleType::Any,
            "Number" => HoleType::Number,
            "Quantity" => HoleType::Quantity,
            "Moment" => HoleType::Moment,
            "Period" => HoleType::Period,
            "Zone" => HoleType::Zone,
            "Bool" => HoleType::Bool,
            "Text" => HoleType::Text,
            "List" => HoleType::List,
            "Function" => HoleType::Function,
            _ => return None,
        })
    }
}
