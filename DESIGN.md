# Design: a weaver's studio

**Rule: the tools are undyed, only thoughts carry dye.** Every surface, button and icon is linen, wool or charcoal. Colour appears only where a researcher has put a code. The one exception is a soft red for errors.

## Materials

| Token | Light (undyed linen) | Dark (charcoal wool) | Use |
|---|---|---|---|
| `--frame` | `#d3d0c4` | `#1b1a18` | window frame, woven texture |
| `--panel` | `#e4e2d8` | `#262522` | side panels, toolbars |
| `--sheet` | `#f3f2ec` | `#201f1d` | reading surface, tables |
| `--raised` | `#faf9f5` | `#302e2a` | menus, dialogs, inputs |
| `--ink` | `#262522` | `#e6e2d6` | text |
| `--ink-2` | `#4c4a42` | `#b9b4a6` | secondary text |
| `--ink-3` | `#5a574d` | `#a5a092` | hints, still AA on every surface |
| `--line` | `#c3bfb1` | `#3b3934` | rules |
| `--thread` | `#262522` | `#e6e2d6` | primary buttons, focus, selection edge |
| `--fault` | `#94301f` | `#f0a08e` | errors only |

The frame and the loom margin carry a fine plain-weave pattern drawn in CSS, about 3 px, at low contrast. It never sits under text that has to be read.

## Dyes

Sixteen natural dyes, each with its own tone for linen and for charcoal: madder, weld, woad, walnut, cochineal, Lincoln green, onion skin, logwood, indigo, nettle, orchil, safflower, privet, oak gall, cutch, lichen. The colour picker uses these names. Codes are never told apart by colour alone: the name is always one hover or glance away.

## Type

- **Newsreader** (serif) for what participants said and what the researcher wrote: texts, quotes, memos, code definitions.
- **Figtree** (sans) for tools: menus, labels, tables, numbers with tabular figures.
- Sizes: 11, 12, 13, 14, 17, 22. Reading text is 17/28 by default and can be changed.

## Shape

- 4 px grid. Controls 28 px, primary 30 px, rows 28 px.
- Radius 3 px for controls, 5 px for floating panels. Woven cloth has corners.
- Shadows only on things that float.

## Signature: the loom margin

Each code used in a text has its own warp thread beside it. Undyed where nothing is coded, dyed and thicker where the code applies. A weft thread runs from the first and last line of a coded passage to its warp and passes over and under the others, so the eye can follow a stripe back to its exact lines. Above the text the warps bend together and are tied into their themes. Names of themes that stand close together climb like stairs, up to five rows, three on a low window, so none covers another. The Themes view shows the same gathering for the whole project, with thread weight for the number of quotes.

## Motion

120 to 200 ms, ease-out. A new stripe is drawn down its thread; themes gather when they change. Nothing moves on typing or arrow keys. All of it stops with `prefers-reduced-motion`.

## Findings: the cloth is judged

Three desks share one view. Quotes for and against a finding lie on two piles and differ in words and position, never in red and green: evidence against is not an error. A manuscript is shown as its own page in Newsreader. A changed word is underlined, a word left out is dashed, and a sentence says the same in words.

## First screen

One sentence, the sample study, and a length of 2/2 twill drawn in SVG. Nothing else asks for attention.

## High contrast and print

With Windows high contrast the system colours replace all of the above. Selection gets an outline, dyes stay, and names always stand beside them. On paper the text keeps its margin with the names of the codes.
