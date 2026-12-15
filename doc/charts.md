# Charts

Charts float over a sheet like in common spreadsheets: line, column, bar, area, scatter, bubble,
histogram, box plot, waterfall, pie, doughnut, radar and combo charts in a matplotlib-like
style, drawn as images with the **Kitty graphics protocol**.

## Terminal support

Charts need a terminal with graphics: the Kitty graphics protocol (kitty, Ghostty; best:
charts clip at the table edges and the cell under the cursor shows through), or Sixel or the
iTerm2 protocol (e.g. WezTerm, foot, iTerm2; the visible part of a chart is painted as an
image, and charts are hidden while a menu or dialog is open). calcrs asks the terminal at
startup. In other terminals, a chart shows as a box with "Not working in this terminal";
everything else works as usual.

**tmux** passes the images through when passthrough is on. calcrs switches it on for its own
pane when it detects tmux; to switch it on everywhere, add this to `tmux.conf`:

```
set -g allow-passthrough on
```

## Creating a chart

1. Select the data, including the names and labels (e.g. `A1:C13` with months in column A
   and one series per column). Without a selection, the filled region around the cursor
   is used.
2. Data › New chart… (`<leader> p n`) opens the Chart dialog. calcrs guesses the layout:
   - **Series in**: `columns`, or `rows` when the range is wider than it is tall.
   - **Names in**: the first row holds the series names (when it holds text).
   - **Labels in**: the first column holds the category labels, e.g. months or dates. In a
     scatter chart these are the x values.
3. Choose the **Type**, type a **Title** and the other options (below). `Enter` creates the
   chart to the right of the data and selects it, so you can move it right away.

### Types and options

| Type | Shows |
|---|---|
| `line` | a line per series over the categories |
| `column` / `bar` | vertical / horizontal bars, one per series and category |
| `area` | the area under each line, see-through so the series overlap |
| `scatter` | points at (x, value); the labels column holds the x values |
| `bubble` | like `scatter`, with a bubble size per point: the series come in **pairs** of columns (values, then sizes); a bubble's area is proportional to its size |
| `histogram` | how the values of each series are distributed: counts per bin |
| `box` | one box per series: median, quartiles (box), whiskers to the furthest values within 1.5 × the box height, outliers as dots |
| `waterfall` | the **first series** as changes: each bar starts where the previous one ended (increase blue, decrease orange); categories whose name contains "total" show the running total (gray, their own value is ignored) |
| `pie` | the shares of the **first series** (positive values), names outside, percentages inside |
| `doughnut` | a pie with a hole; **each series is a ring** (the first inside), a category has the same color on every ring |
| `radar` | the categories are spokes (at least 3), each series a lightly filled outline; the grid shows the value ticks |
| `combo` | columns and lines mixed, with a **second value axis** on the right |

The dialog shows only the fields that fit the type:

- **X axis title / Y axis title**: the titles of the horizontal and the vertical axis (as on
  screen, so for `bar` charts the value axis is X).
- **Gridlines**: `none`, `value axis` (lines across the chart at the value ticks:
  horizontal, vertical for `bar` charts) or `both axes`; faint lines under the data.
- **Data labels**: the values written at the bars (above, or inside stacked segments; 100%
  stacking shows the shares), points and areas; histograms show the counts. The value axis
  gets some room at the top for them.
- **Log scale**: a logarithmic value axis with ticks at the powers of ten (both value axes
  of a combo chart; not with 100% stacking). Values of 0 and below cannot be shown and are
  left out; bars start at the bottom of the axis. **Log scale (x)** does the same for the x
  axis of scatter charts. Bounds must be above 0.
- **Lines** (`scatter`): connects the points in data order (the usual "scatter with lines").
- **Bin width** (`histogram`): see below.
- **Stacking** (`column`, `bar`, `area`): `none` (side by side / overlapping), `stacked`
  (on top of each other; negative bars stack downwards), `100%` (shares of each category's
  total, the axis runs to 100%).
- **Markers** (`line`, `radar`, and the lines of `combo`): a dot at every data point.
- **Trendline** (`scatter`): see below.
- **Step lines** (`line`, and the lines of `combo`): each value holds until the next point
  (stairs instead of slopes).
- **Error bars** (`line`, `column`, `bar`, `scatter`, `bubble`, `combo`; not stacked):
  `fixed` (± the amount, default 1), `percent` (± that percent of each value, default 5),
  `stddev` (± that many standard deviations of the series, default 1), `stderr` (± the
  standard error). The axis scale includes them.
- **Legend**: `no`, `auto` (the corner with the least data), a corner (`upper right`, …),
  or outside the plot (`right`, `bottom`; the plot gets smaller for it).
- **Series colors**: below the other fields, one row per series: `auto` (matplotlib's color
  cycle) or one of `blue`, `orange`, `green`, `red`, `purple`, `brown`, `pink`, `gray`,
  `olive`, `cyan`. (Pies and doughnuts color their categories, waterfalls their kind of
  bar.)
- **Value min / max**, **X min / max**: see below.

### Histograms

A histogram counts how many values of each series fall into each bin; the categories
(labels column) are not used. The bins are the same for all series, which overlap
see-through when there are several.

- **Bin width** empty (`auto`): Scott's rule like common spreadsheets (3.5 · standard deviation /
  count^(1/3)), rounded up to 1, 2, 2.5 or 5 times a power of ten, e.g. 25.
- Bins start at a multiple of the width (with width 10: 0–10, 10–20, ...); a value on a
  bin edge belongs to the higher bin. At most 500 bins.

### Trendlines

Scatter charts can show a **trendline** for every series: a least-squares fit, drawn dashed
in the series' color across the whole x axis. The types are those of common spreadsheets:

| Trendline | Equation | Needs |
|---|---|---|
| `linear` | y = a·x + b | |
| `exponential` | y = b·e^(a·x) | all values > 0 |
| `logarithmic` | y = a·ln(x) + b | all x > 0 |
| `power` | y = b·x^a | all x and values > 0 |
| `polynomial` | y = a·x² + b·x + c | at least 3 points |
| `moving_average` | the average of the last *period* points (field **Period**, default 2), in data order | at least *period* points |

The legend names them like common spreadsheets, e.g. `Linear (Sales)`, `3 per. Mov. Avg. (Sales)`. **Equation, R²** adds the equation
and R² there (`Linear (Sales): y = 1.5x + 2, R² = 0.9871`); it shows the legend even when the
legend is switched off. The results match common spreadsheets: exponential and power trendlines are
fitted to the logarithms, and their R² is that of this fit. A series whose data does not
allow the fit (e.g. a value <= 0 for an exponential trendline, or fewer than two points)
gets no trendline.

### Combo charts

A combo chart shows each series either as **columns or as a line**, on the **left or the
right** value axis, e.g. revenue as columns and the margin in % as a line. The dialog has one
row per series (named after its header) where `Left`/`Right` cycle through `column, left`,
`column, right`, `line, left` and `line, right`. A new combo chart starts like the usual ones
"column – line on secondary axis": all series columns on the left, the last one a line on
the right.

- The right axis scales itself to its own series; **Right axis min / max** and **Right axis
  title** work like those of the left axis.
- Columns of all column series share each category's width.
- In the legend, series on the right axis are marked `(right)`.
- If every series is on the right, the chart simply uses one axis.

### Axis scaling

The axes scale themselves to the data (with a small margin; bars always include 0). To
fix a scale, fill in the bound fields of the Chart dialog:

- **Value min / max**: the value axis (y; x for `bar` charts).
- **X min / max**: the x axis of `scatter` charts (the other types show categories there,
  so these fields are hidden).

Leave a field empty (shown as `auto`) for automatic scaling; you can set only one end.
Numbers use `.` as decimal point (`,` works too). Min must be below max. Data outside the
range is cut off at the frame.

Cells that are not numbers (text, empty) leave gaps in the chart.

### Number formats

Axes and data labels show numbers in the format of their cells: each series uses the
format of its first number (currency, percent, decimals, date, ...), the value axis that of
its first series (the right axis of a combo chart that of its first series there), and the
x axis of a scatter chart that of the x values, so dates are shown as dates. Number
settings (separators, currency symbol, date style) apply. Plain numbers are shown compactly
(`2.5`, `20`). Exceptions: 100% stacking shows shares, histograms show counts, trendline
equations are plain numbers. Charts follow the data:
when a value changes, the chart is drawn again.

## Moving and resizing

A chart covers a rectangle of screen cells starting at its anchor cell.

**With the mouse:** drag the chart to move it; its top-left corner snaps to a cell. Drag
its bottom-right corner to resize it. Each drag is one undo step. (Needs `mouse` on, the
default.)

**With the keyboard:**

1. Put the cursor on a cell under the chart and use Data › Select chart (`<leader> p s`).
   If the cursor is not on a chart, the sheet's first chart is selected. The selected chart
   gets a frame, and the status line shows its size, its anchor and the keys.
2. In chart mode (`CHART`):

   | Key | Action |
   |---|---|
   | arrows | move by one cell |
   | `Shift+Left` / `Shift+Right` | narrower / wider (2 columns) |
   | `Shift+Up` / `Shift+Down` | shorter / taller (1 row) |
   | `Tab` / `Shift+Tab` | next / previous chart |
   | `Enter` | edit (Chart dialog) |
   | `Delete` | delete the chart |
   | `Esc` | done |

Everything you move and resize until `Esc` is one undo step, and the cursor goes back to
where it was.

## Copy, paste, duplicate

- Data › Duplicate chart (`<leader> p u`, in chart mode `Ctrl+D`): a copy slightly below
  and right of the chart, selected so you can move it.
- Data › Copy chart (`<leader> p c`, in chart mode `Ctrl+C`) and Data › Paste chart
  (`<leader> p v`): pastes the chart with its top-left corner at the cursor, also on another
  sheet. A chart always shows its own sheet's cells, so on another sheet it shows the same
  range there (the status line says so).

Each is one undo step.

## Export as PNG

Data › Export chart as PNG… (`<leader> p p`, in chart mode `Ctrl+E`, command
`export_chart [file]`) saves the chart at the cursor (or the sheet's first chart) as a PNG
image, rendered at twice the resolution it has on screen and with the theme's chart colors.
The prompt suggests `<workbook>-<sheet>-chart1.png` next to the workbook; `.png` is added
when the name has no extension. An existing file is overwritten only after the prompt asked
again; `export_chart! file` overwrites directly.

## Editing and deleting

- Data › Edit chart… (`<leader> p e`) opens the Chart dialog for the chart at the cursor (or
  the first one). Changing the data range guesses its layout again.
- Data › Delete chart (`<leader> p d`) deletes the chart at the cursor (undoable).
- While the cursor is on a cell under a chart, that cell shows through the chart, so you
  can see what you are editing.

## Rows, columns and sheets

- Inserting or deleting rows and columns moves the data range and the anchor like a range
  format. A chart whose data is deleted completely is removed.
- Sorting reorders the cells of the range, so the chart shows the new order.
- Cut and paste of cells that contain a chart's whole data range moves the range along
  (also to another sheet), like a formula reference.
- The data can be on another sheet: type `Data!A1:C13` (or `'My Data'!A1:C13`) as the data
  range. Renaming that sheet updates it, inserting or deleting rows and columns there moves
  it, and deleting the sheet leaves the chart without data (`#REF!A1:C13`); undo restores
  it.

## Colors

Charts use matplotlib's colors (`tab10`) for the series. The background and the
text/axis color come from the theme's `chart` element (`#rrggbb`; without one, black on
white). The shipped `dark`, `light` and `tokyo-night` themes set it. Theme files written by
an older version do not have it: add a line like this:

```yaml
chart: { fg: "#c0caf5", bg: "#1a1b26" }
```

## In the file

```yaml
sheets:
  - name: Sales
    charts:
      - type: line           # line, column, bar, area, scatter, bubble, histogram, box,
                             # waterfall, pie, doughnut, radar, combo
        data: A1:C13         # or Data!A1:C13 for another sheet
        anchor: E2           # top-left cell
        size: 60x18          # screen columns x rows (10..290 x 4..290)
        header: true         # names in the first row
        labels: true         # labels in the first column
        title: Monthly sales
        series_in: rows      # optional, default columns
        legend: false        # optional, default true
        grid: value          # optional gridlines: value or both (default none)
        x_title: Month       # optional axis titles
        y_title: Amount
        stacking: stacked    # column, bar, area: stacked or percent (default: side by side)
        markers: true        # line charts
        trendline: linear    # scatter: linear, exponential, logarithmic, power, polynomial
        trend_equation: true # scatter: equation and R² in the legend
        data_labels: true    # values at the bars, points and areas
        log_scale: true      # logarithmic value axis
        x_log: true          # scatter: logarithmic x axis
        lines: true          # scatter: lines through the points
        bin_width: 5         # histogram (default automatic)
        steps: true          # line charts: step lines
        error_bars: percent  # fixed, percent, stddev, stderr
        error_amount: 10     # (default 1, percent 5)
        period: 3            # moving average trendline (default 2)
        legend_position: right  # upper_right, upper_left, lower_right, lower_left, right, bottom
        colors: [auto, red]  # per series: auto or a color name
        series:              # combo charts: type and axis per series, in order
          - { type: column, axis: left }
          - { type: line, axis: right }
        y2_title: Margin     # combo: title and bounds of the right axis
        value2_min: 0
        value2_max: 0.5
        value_min: 0         # optional axis bounds (omitted = automatic)
        value_max: 100
        x_min: 0             # scatter charts only
        x_max: 10
```
