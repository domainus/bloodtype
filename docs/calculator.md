# Calculator

Root search's first row answers what you type, when it reads as a calculation: `2 + 2`,
`1 m to ft`, `15% tip on 80 usd`, `days until dec 25`, `5pm ldn in sf`. Enter copies the answer;
⌘↵ pastes it into the app in front. `bloodtype calc QUERY [--explain]` asks the same engine from the
command line, and Quick AI has it as the `calc` tool.

Everything beyond the core comes from plugins, through one contribution, `ctx.AddCalc`. This page
is the guide for writing one. It is written for a coding agent: every rule here is exact. (In the
Blood Type repository the engine is `crates/rycast-calc` and the feature on top `features/calculator` (the grammar from plugins' sets, the answer row, `bloodtype calc`);
a plugin author never needs either.)

## How it fits together

```mermaid
flowchart LR
    P["plugin init.js<br/>ctx.AddCalc(set)"] -->|data, once| H[plugin host]
    H -->|sets changed| G["Grammar<br/>core + every plugin's sets"]
    Q[typed query] --> L[lex] --> R["parse: every reading<br/>(core rules + phrases)"]
    G --> R
    R --> E[evaluate each reading] --> K["rank: most phrase words,<br/>then fewest phrases, then first"] --> A[answer row]
```

No plugin JavaScript runs while the user types. A plugin hands over data ahead of time; the host
rebuilds the grammar only when some plugin's sets change.

## A set

```js
ctx.AddCalc({
  id: "kitchen",            // unique within the plugin
  asOf: "2026-12-09",       // optional: shown as "kitchen as of 2026-12-09" under answers that used it
  names: [ /* CalcName */ ],
  phrases: [ /* CalcPhrase */ ],
});
```

- Calling `AddCalc` again with the same `id` replaces the whole set. That is how a rate table
  refreshes: fetch in a background task, then `AddCalc` the new table under the same id.
- A set loads whole or not at all. If any name or phrase fails a check, the set is rejected, the
  reason is logged (`bloodtype: calculator set <plugin>/<id> not loaded: …`), and the last copy of
  that set that did load stays in use.
- Sets may use names from other sets, in this plugin or another. Load order doesn't matter.

## Names

A name binds a word to exactly one definition. `kind` decides which other fields it takes; any
field that doesn't go with the kind rejects the set.

| kind | takes | means | example |
|---|---|---|---|
| `BaseUnit` | `dimension`, `prefixes?`, `decimals?` | starts a new dimension; its value is 1 of it | `{name: "eur", kind: "BaseUnit", dimension: "money", decimals: 2}` |
| `Unit` | `value`, `prefixes?`, `zero?`, `decimals?` | a unit defined by an expression; can follow a number and `to` | `{name: "ft", aliases: ["feet", "foot"], kind: "Unit", value: "12 in"}` |
| `Value` | `value` | a constant, zone, list, anything that isn't a unit; can't follow `to` | `{name: "ldn", kind: "Value", value: "zone(\"Europe/London\")"}` |
| `Function` | `params`, `body` | a function in the calculator language | `{name: "half", kind: "Function", params: [{name: "x"}], body: "x / 2"}` |

Rules:

- **No redefinition.** A name (or alias) that any loaded set already defines rejects your set,
  including the core's (`m`, `s`, `h`, `day`, `%`, `sqrt`, …). Lookup tries the exact spelling
  first, then ignores case when only one name fits, so `USD` finds `usd`.
- **`prefixes`** makes prefixed names for a unit: `Si` adds `T G M k h da d c m µ u n p f`
  (`km`, `mg`), `Binary` adds `Ki Mi Gi Ti Pi` plus the SI ones. A name written out by any set
  wins over a made one.
- **`decimals`** on a BaseUnit fixes the decimals shown for an answer in exactly that dimension
  (2 for money: `92.00 usd`). On a Unit it fixes them for an answer shown in that unit, over the
  dimension's (`btc` takes 8: `0.00107527 btc`, while `usd` keeps money's 2).
- **`zero`** (Unit only) is for offset scales. `°C` is `value: "K", zero: "273.15 K"`: `23 °C` is
  an absolute temperature and `to °C` subtracts the zero again.
- A Unit's `value` must evaluate to a nonzero quantity or period.
- One dimension has one BaseUnit. To add a currency, make it a `Unit` of the existing base
  (`{name: "usd", kind: "Unit", value: "0.86 eur"}`), not a second BaseUnit.

## Phrases

A phrase is a word pattern with typed holes, rewritten to an expression.

```js
{ pattern: "{p:Number} % tip on {x:Any}", body: "x * (1 + p / 100)" }
```

- The pattern is words and symbols separated by spaces, with holes written `{name:Type}`. It needs
  at least one word. Hole names are unique within the pattern and are names in the body.
- Words match ignoring case. Symbols match exactly.
- The pattern is matched against the query as the calculator reads it, token by token, and
  numbers can be pattern words. `l/100km` reads as `l / 100 km`, so the pattern is
  `{x:Number} l / 100 km to mpg`. `bloodtype calc QUERY --explain` prints the words it read.
- A phrase word may be a name that's taken (`us` is microseconds, `uk` a zone), so short words
  that clash as names still work as phrase words.
- A shortcut typed alone (`standup`) must be a phrase with no holes: a lone name, even a `Value`,
  gets no row.
- A hole takes any expression, including another phrase, so phrases nest
  (`20% off 15% tip on 80 usd`).
- A hole's type filters readings: a reading whose hole value has another type is dropped.
- Two phrases with the same pattern and hole types reject the later set.

### Hole and parameter types

| Type | accepts |
|---|---|
| `Any` | anything (the default) |
| `Number` | a quantity with no unit (`3`, `1/3`, `12%` is not: `%` is a unit) |
| `Quantity` | a number with or without a unit |
| `Moment` | a date or date and time (`dec 25`, `5pm`, `now`) |
| `Period` | calendar months and days (`3 months`, `2 weeks`) |
| `Zone` | a time zone (`zone("Asia/Tokyo")`, or a city: `tokyo`) |
| `Bool`, `Text`, `List`, `Function` | as named |

## Which reading wins

Every way to read the query is evaluated. Among the readings that succeed:

1. the one whose phrases cover the most words wins,
2. then the one using the fewest phrases,
3. then the first found.

So a phrase beats the plain arithmetic reading of the same words, and a ranked tie never needs
your attention. `bloodtype calc QUERY --explain` prints every reading, ranked, with its value or
error.

## The language

Values are exact fractions. Floats appear only where the math needs them (`sqrt` of a
non-square, trig, logs), and an answer shows at most 6 decimals.

| | syntax |
|---|---|
| numbers | `12`, `1.5`, `1_000`, `1e6`, `0x1f`, `0b101`, `0o17` |
| units | `5 m`, `100 km / 2 h` (a number and its unit bind tighter than `/`: write `5 K / 9`, not `5 / 9 K`); a currency sign before its amount reads after it: `$5` is `5 $` |
| conversion | `x to unit` (only units after `to`; a Function after `to` is called: `255 to hex`) |
| arithmetic | `+ - * / mod ^` (`^` is right to left; `-3 ^ 2` is -9) |
| spoken | `plus`, `minus`, `times`, `multiplied by`, `divided by`, `mod`, `to the power of`, `squared`, `cubed`, `percent` |
| comparison | `== != < <= > >=`, `and`, `or`, `not`, `true`, `false` |
| text, lists | `"text"`, `[1, 2, 3]` |
| local name | `let i = r / 100 / 12; p * i / (1 - (1 + i) ^ -k)` |
| choice | `if c then a else b`; `and`/`or` skip the right side when the left decides |
| function | `x => x * 2`, `(a, b) => a + b`, called as `f(1, 2)` |
| dates | `2026-12-25`, `dec 25`, `25 dec 2026`, `5pm`, `17:30`, `now`, `today`, `tomorrow`, `yesterday` |

Plain numbers: dividing by a unit removes it. `(w / kg) / (h / m) ^ 2` is a BMI as a plain number,
where `w / (h ^ 2)` would show in a unit made of what was typed (`kg/cm^2`). `round(x, 0.1)` rounds
a plain number to one decimal; a quantity needs a step in its own dimension (`round(d, 0.1 km)`), so
the usual way is to divide by the unit, round, and multiply back: `round(v / mpg, 0.01) * mpg`.
`text(x)` writes a number as the answer row would, without trailing zeros (`23.0` is `23`). A body
may also answer text (`text(x) + " l/100km"`) for a result that isn't a unit, but text can't be
used in further math, and ↵ copies the whole text.

Two quantities typed side by side fill two holes (`bmi {h:Quantity} {w:Quantity}` reads
`bmi 180 cm 75 kg`), and `5 ft 11 in` already reads as one length. A hole can't test a quantity's
dimension: comparing different dimensions is an error, so give each order its own phrase rather than
guessing which hole got which.

Dates: a date without a year is the nearest one. `moment ± period` is calendar math
(`jan 31 + 1 month` is Feb 28). `moment ± time` adds exact seconds. `moment - moment` is a
duration. `1 month` converts to time as 30.436875 days.

### Built-in functions

| group | functions |
|---|---|
| math | `sqrt cbrt abs floor ceil ln exp sin cos tan asin acos atan`, `round(x[, step])`, `log(x[, base])`, `min_of(…)`, `max_of(…)`, `gcd(a, b)`, `is_prime(n)` (false for a fraction) |
| lists | `len`, `sum(…)`, `map(xs, f)`, `filter(xs, f)`, `all(xs, f)`, `any(xs, f)`, `reduce(xs, f, start)`, `range([a,] z)`, `sort`, `item(xs, i)` (negative counts from the end) |
| text | `upper`, `lower`, `slice(t, a[, z])`, `text(v)` |
| dates | `date(y, m, d)`, `weekday` (Monday is 1), `year_of`, `month_of`, `day_of`, `period(months, days)`, `at(moment, zone)` (the same instant elsewhere), `wall(moment, zone)` (the same wall-clock time, read in that zone), `zone("Area/City")` |
| formats | `hex`, `bin`, `oct`, `base(x, b)`, `fraction`, `mixed`, `sci`, `timespan` |
| errors | `fail(text)`: the reading fails with `text` as its error |

Constants: `pi`, `e`. From the clock: `now`, `today`, `tomorrow`, `yesterday`, and `local_zone`,
the home time zone (`at(m, local_zone)` shows a moment at home). Core units: `m g s A K mol cd B bit min h day week month year l N J W Pa
Hz V % rad deg °C °F`. Every IANA zone city is a name (`tokyo`, `new_york`, `UTC`).

## What gets a row

No row for a query that does nothing: a lone number, name, date or `5 m`, an error, a
function, or a zone (`new york` alone). The answer shows in the first unit you typed for its dimension (`19 m + 47 cm` shows
`m`), else in a unit named by the phrase that answered, its words first, then its body
(`{x:Number} l / 100 km to mpg` shows mpg), else in base units (`1/m^2`); `to` picks another. A
Function body's units don't count: end a Function that makes a quantity with `to <unit>`. Answers that used a set with `asOf` note it under the row.

## Errors in a Function

A Function says a value is out of its range with `fail`, so the reading fails with that message
instead of answering something wrong:

```js
{ name: "factorial", kind: "Function", params: [{ name: "n", type: "Number" }],
  body: "if n < 0 then fail(\"no factorial below 0\") else reduce(range(1, n + 1), (acc, i) => acc * i, 1)" }
```

`if` evaluates only the branch it takes, so `fail` in the other branch never runs.

## Example: a kitchen plugin

```js
const plugin = require("@bloodtype/plugin");

module.exports = plugin.defineLauncher((ctx) => {
  ctx.AddCalc({
    id: "kitchen",
    names: [
      { name: "cup", aliases: ["cups"], kind: "Unit", value: "236.5882365 ml" },
      { name: "tbsp", kind: "Unit", value: "cup / 16" },
      { name: "flour_density", kind: "Value", value: "0.507 g / ml" },
    ],
    phrases: [
      { pattern: "{v:Quantity} of flour in {u:Quantity}", body: "v * flour_density to u" },
    ],
  });
});
```

`2 cups of flour in g` → `239.900472 g`.
