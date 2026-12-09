# Conditional formatting

Conditional formats change how cells look depending on their values: highlight values over
a limit, stripe every other row, color the largest numbers, show data bars or icons.

## Adding a rule

1. Select the cells.
2. `<leader> h n` (Format › Add conditional rule…).
3. In the rule dialog:
   - **Range**: preset with the selection, can be edited (`A2:D20`).
   - **Rule**: `Left`/`Right`/`Space` cycle through the kinds (list below).
   - **Value** fields as the rule needs them; a sensible value is filled in.
4. `Enter`: the Format dialog opens to choose how matching cells look (for color scales,
   data bars and icon sets the rule is saved right away). `Enter` there saves the rule,
   `Esc` returns to the rule dialog.

## Rule kinds

**Cell value**: `>`, `<`, `>=`, `<=`, `=`, `<>`, *between*, *not between* (two values, any
order). An empty cell counts as 0, like in common spreadsheets.

**Text**: *contains*, *does not contain*, *begins with*, *ends with*; not case-sensitive.

**Special cells**: *blank*, *not blank*, *error*, *no error*.

**Banding**: *odd rows*, *even rows*, *odd columns*, *even columns*, counted from the
range's first row/column (its first row is odd). For striped tables: a rule *even rows*
with a background color.

**Formula**: the cell is formatted when the formula is TRUE (or a non-zero number). Write
it for the **top-left cell** of the range; relative references move along for the other
cells, `$` parts stay:

```
=$C2>100           whole row when column C is above 100 (range A2:F50)
=A2=MAX($A$2:$A$50)
=ISEVEN(ROW())
```

**Statistics over the range** (only numbers count):

| Rule | Value | Matches |
|---|---|---|
| top N values | count, e.g. `10` | the N largest numbers (ties included) |
| bottom N values | count | the N smallest |
| top N % values | percent 1..100 | that share of the largest numbers (at least one) |
| bottom N % values | percent | that share of the smallest |
| above average / below average | – | numbers above / below the average of the range |
| duplicate values / unique values | – | values that occur more than once / exactly once (text without case) |

**Visual rules** (no format needed):

| Rule | Value | Shows |
|---|---|---|
| color scale | 2 or 3 colors from low to high, e.g. `red yellow green` or `#f8696b #63be7b` | a background color between them, by the value's place between the smallest and largest number |
| data bar | a color, e.g. `blue` | a bar in the cell background, as long as the value is large (from 0, or from the smallest negative value) |
| icon set | `arrows` ↑ → ↓, `triangles` ▲ ▬ ▼, `circles` ● | an icon before the value, green / yellow / red for the top / middle / bottom third of the range's numbers |

Values in rules can be literals (`100`, `apple`; `.` as decimal point) or formulas starting
with `=` (`=$F$1` compares against the value in F1).

## Managing rules

`<leader> h h` (Format › Conditional formats…) lists the rules of the sheet, with a preview
and description:

| Key | Action |
|---|---|
| `n` or `Insert` | new rule for the current selection |
| `Enter` | edit the rule |
| `Delete` | remove it |
| `Shift+Up` / `Shift+Down` | move it up / down |
| `Esc` | close |

**Priority:** when several rules match a cell, the **first** in the list wins for each
attribute (one rule may set the color, another one bold). New rules are added at the top.
Rules win over all other formats of the cell.

Rules move and grow with inserted or deleted rows and columns. When cells are moved with cut
and paste, the part of a rule over them moves along. Every change is one undo step.
