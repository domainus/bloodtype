---
name: bloodtype-ui
description: "Write ```ui outlines that Blood Type draws as native frames, rows, statuses, facts, chat lines and controls in an answer. Use when showing a UI mockup, a settings screen, a before-and-after layout, a flow, or a status summary."
---

# UI outlines (`ui`)

In Blood Type, a ```` ```ui ```` code fence in an answer is drawn as real UI parts in Blood Type's theme instead of a code block. Put ordinary Markdown around it. An outline that breaks a rule below shows as plain code, so keep to the grammar.

## Rules

- Every non-blank line starts with a part name from the table below.
- Indent a part's children by **2 spaces** per level (spaces, never tabs).
- At most **120** lines per outline and **4** frames (`box`, `screen`) inside each other.
- Never invent part names, sizes or colours. Colour comes only from `{tone}` words:
  - **Done (green):** `{done}`, `{ship}`, `{merged}`, `{landed}`, `{built}`, `{fixed}`, `{live}`, `{works}`, `{pass}`, `{ok}`, `{yes}`
  - **Risk (red):** `{risk}`, `{blocked}`, `{broken}`, `{bug}`, `{fail}`, `{error}`, `{warning}`, `{danger}`, `{revert}`, `{no}`
  - **Proposal (orange):** `{proposal}`, `{plan}`, `{next}`, `{draft}`, `{hold}`, `{pending}`, `{waiting}`, `{todo}`, `{review}`, `{decide}`
  - **Working (blue):** `{working}`, `{running}`, `{building}`
  - **Accent:** `{accent}`, `{primary}`, `{pick}`, `{recommended}`

## Parts

| Syntax | Children | Draws |
| --- | --- | --- |
| `row` | any part | kids side by side |
| `col` | any part | kids stacked, as one column of a row |
| `box [Title]` | any part | a quiet card, its title a faint label |
| `screen [Title]` | any part | a desktop window around its kids |
| `arrow` | none | points from the kid before to the next (inside a `row`) |
| `title Words` | none | a short heading |
| `text Words` | none | a sentence |
| `item [{tone}] Label [· detail]` | none | a row with a status dot and a quiet detail |
| `kv Label: [{tone}] value [· detail]` | none | a label and its value, ruled like facts |
| `say Who [{how}]: words` | only `tools` | a chat line: `You` on the right, others left |
| `tools a, b` | none | the tools the chat line above used |
| `toggle {on\|off} Label` | none | a switch, right-aligned beside its label |
| `button [{primary}] Label` | none | a button |
| `field [Placeholder]` | none | a text field |
| `chips a, b, c` | none | small labels in a row |
| `rule` | none | a hairline |

## Examples

A settings screen:

```ui
screen Hyper Key
  title Caps Lock as Hyper
  toggle {on} Hold Caps Lock for ⌃⌥⇧⌘
  toggle {off} Tap it for Escape
  row
    button {primary} Save
    button Cancel
```

Where work stands, before and after:

```ui
row
  box Before
    item {risk} Theme · drawn by hand
  arrow
  box After
    item {done} Theme · from the palette
    kv Owner: You
```

A conversation:

```ui
screen Quick AI
  say You: open my notes
  say Quick AI: Opened Notes.
    tools bloodtype.open
```

Check a picture you make with Blood Type's `preview` tool when it matters how it looks.
