# Examples

Workbooks to open with calcrs, e.g. `calcrs examples/charts.sheet.yaml`.

| File | Shows |
|---|---|
| `charts.sheet.yaml` | every chart type, one per sheet (line, column, bar, area, scatter, bubble, histogram, box, waterfall, pie, doughnut, radar, combo), each next to its data and with typical options: markers, data labels, stacking, a trendline with its equation, a secondary axis |

Charts are drawn as images with the Kitty graphics protocol (Kitty, Ghostty, WezTerm, …,
also inside tmux); other terminals show a box with the chart's title. Switch sheets with
`Ctrl+PageDown` / `Ctrl+PageUp`; `<leader> p s` selects the chart of a sheet and `Enter`
opens its settings.

The files are plain YAML: read them to see how a workbook is written (see
[the file format](../doc/data-and-files.md#the-file-format)). A test loads every file
here, so they stay valid.
