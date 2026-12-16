# Key reference

Default keys. `<leader>` is `Ctrl+Space` unless changed; after pressing it, the status line
shows the possible next keys. The action names in the right column are used for your own
key bindings and on the command line.

## Navigate mode

### Moving and selecting

| Key | Action | Name |
|---|---|---|
| arrows | move | `move_left` … `move_down` |
| `Tab` / `Shift+Tab` | right / left | `move_right` / `move_left` |
| `PageUp` / `PageDown` | one screen | `page_up` / `page_down` |
| `Home` | column A | `goto_row_start` |
| `Ctrl+Home`, `<leader> g` | A1 | `goto_first_cell` |
| `Ctrl+G` | go to cell or range | `go_to` |
| `Shift+arrows` | select | `select_left` … `select_down` |
| `Esc` | end the selection | `clear_selection` |

### Editing

| Key | Action | Name |
|---|---|---|
| `Enter`, `F2` | edit the cell | `edit_cell` |
| typing | replace the content | |
| `Delete` | clear contents | `clear_cell` |
| `Ctrl+Z` / `Ctrl+Y` | undo / redo | `undo` / `redo` |
| `Ctrl+C` / `Ctrl+X` / `Ctrl+V` | copy / cut / paste | `copy` / `cut` / `paste` |
| `<leader> v v` / `v c` / `v f` | paste / content only / format only | `paste` / `paste_content` / `paste_format` |
| `<leader> v p` | format painter | `format_painter` |
| `<leader> e r` | recover autosaved changes | `recover_autosave` |
| `<leader> d +` / `d -` | subtotals / remove subtotals | `subtotals` / `remove_subtotals` |
| `Ctrl+D` / `Ctrl+R` | fill down / right | `fill_down` / `fill_right` |
| `<leader> n d` / `n r` | fill series down / right | `fill_series_down` / `fill_series_right` |
| `Ctrl+F` | find | `find` |
| `F3` / `Shift+F3` | find next / previous | `find_next` / `find_previous` |
| `<leader> /` | find and replace | `replace` |
| `<leader> k e` / `k d` | edit / delete the cell's note | `edit_note` / `delete_note` |
| `<leader> + r` / `+ c` | insert rows / columns | `insert_rows` / `insert_columns` |
| `<leader> - r` / `- c` | delete rows / columns | `delete_rows` / `delete_columns` |

### Formatting

| Key | Action | Name |
|---|---|---|
| `Ctrl+B`, `<leader> b` | bold | `toggle_bold` |
| `<leader> i` | italic | `toggle_italic` |
| `Ctrl+U`, `<leader> u` | underline | `toggle_underline` |
| `<leader> x` | clear formatting | `clear_format` |
| `<leader> t o` / `t a` | border outline / all | `border_outline` / `border_all` |
| `<leader> t b` / `t t` / `t l` / `t r` | border bottom / top / left / right | `border_bottom` / `border_top` / `border_left` / `border_right` |
| `<leader> t n` | remove borders | `border_none` |
| `<leader> f` | Format dialog | `format_dialog` |
| `<leader> r` | range formats | `range_manager` |
| `<leader> h n` | add conditional rule | `new_conditional_rule` |
| `<leader> h h` | conditional formats | `conditional_formats` |
| `<leader> c l` / `c h` / `c f` | column wider / narrower / fit | `widen_column` / `narrow_column` / `fit_column` |
| `<leader> c w` | wrap text on/off | `toggle_wrap` |
| `<leader> l m` / `l c` / `l u` | merge / merge and center / unmerge | `merge_cells` / `merge_center` / `unmerge_cells` |
| `<leader> c t` / `c s` / `c a` | row taller / shorter / automatic height | `row_taller` / `row_shorter` / `row_auto` |
| `<leader> z r` / `z c` | hide rows / columns | `hide_rows` / `hide_columns` |
| `<leader> z u` / `z a` | unhide in the selection / all | `unhide` / `unhide_all` |
| `<leader> z g` / `z G` | group rows / columns | `group_rows` / `group_columns` |
| `<leader> z x` / `z X` | ungroup rows / columns | `ungroup_rows` / `ungroup_columns` |
| `<leader> z -` / `z +` | collapse / expand group | `collapse_group` / `expand_group` |

### Data, sheets, files

| Key | Action | Name |
|---|---|---|
| `<leader> d a` / `d d` | sort ascending / descending | `sort_ascending` / `sort_descending` |
| `<leader> d s` | Sort dialog | `sort_dialog` |
| `<leader> d u` | remove duplicates | `remove_duplicates` |
| `<leader> d t` | text to columns | `text_to_columns` |
| `<leader> j n` / `j e` | new pivot table / edit the one at the cursor | `new_pivot` / `edit_pivot` |
| `<leader> j r` / `j d` | refresh all pivot tables / delete the one at the cursor | `refresh_pivots` / `delete_pivot` |
| `<leader> a a` | AutoFilter on / off | `autofilter` |
| `<leader> a f` | filter the cursor's column | `filter_column` |
| `<leader> a x` | clear all filters | `clear_filters` |
| `<leader> d v` | data validation of the selection / cell | `validation` |
| `<leader> d l` | pick from the cell's list of allowed values | `pick_from_list` |
| `<leader> y n` / `y y` | define a name / list the names | `define_name` / `names` |
| `<leader> d b` / `d n` | format as table (edit the table at the cursor) / convert table to range | `format_table` / `convert_to_range` |
| `<leader> d g` / `d o` | goal seek / solver | `goal_seek` / `solver` |
| `<leader> d c` | calculation options (iterative calculation) | `calculation_options` |
| `<leader> d x` | refresh links to other workbooks | `refresh_links` |
| `Shift+F11`, `<leader> s n` | new sheet | `new_sheet` |
| `Ctrl+PageDown` / `Ctrl+PageUp`, `<leader> s l` / `s h` | next / previous sheet | `next_sheet` / `prev_sheet` |
| `<leader> s r` | rename sheet | `rename_sheet` |
| `<leader> s d` | delete sheet | `delete_sheet` |
| `Ctrl+Shift+PageUp` / `PageDown`, `<leader> s H` / `s L` | move sheet left / right | `move_sheet_left` / `move_sheet_right` |
| `<leader> s f` / `s t` / `s c` | freeze panes / top row / first column | `freeze_panes` / `freeze_top_row` / `freeze_first_column` |
| `<leader> s s` | split / unsplit panes | `split_panes` |
| `F6` / `Shift+F6` | next / previous pane | `next_pane` / `prev_pane` |
| `<leader> p n` | new chart | `new_chart` |
| `<leader> p s` | select chart (chart mode) | `select_chart` |
| `<leader> p e` | edit chart | `edit_chart` |
| `<leader> p d` | delete chart at the cursor | `delete_chart` |
| `<leader> p c` / `p v` | copy chart / paste chart at the cursor | `copy_chart` / `paste_chart` |
| `<leader> p u` | duplicate chart | `duplicate_chart` |
| `<leader> p p` | export chart as PNG | `export_chart` |
| `Ctrl+S`, `<leader> w` | save | `save` |
| `F12` | save as | `save_as` |
| `Ctrl+O` | open | `open` |
| `Ctrl+N` | new workbook | `new_file` |
| `<leader> e e` / `e i` | export / import (CSV, YAML, JSON) | `export` / `import` |
| `<leader> e c` | export the sheet as CSV (quick) | `export_csv` |
| `<leader> e p` | print to PDF (Print dialog) | `print_pdf` |
| `<leader> o` | settings | `settings` |
| `<leader> :` | command line | `command` |
| `Ctrl+Q`, `<leader> q` | quit | `quit` |
| `F10`, `<leader> m` | menu | `menu` |
| `Shift+F10`, `<leader> .` | context menu at the cursor | `context_menu` |
| `Alt+F` / `E` / `S` / `O` / `D` | File / Edit / Sheet / Format / Data menu | `menu_file` … `menu_data` |

## Chart mode

A selected chart (see [Charts](charts.md)).

| Key | Action | Name |
|---|---|---|
| arrows | move by one cell | `chart_left` / `chart_right` / `chart_up` / `chart_down` |
| `Shift+Left` / `Shift+Right` | narrower / wider | `chart_narrower` / `chart_wider` |
| `Shift+Up` / `Shift+Down` | shorter / taller | `chart_shorter` / `chart_taller` |
| `Tab` / `Shift+Tab` | next / previous chart | `chart_next` / `chart_previous` |
| `Enter` | edit (Chart dialog) | `chart_edit` |
| `Delete` | delete | `chart_delete` |
| `Ctrl+C` / `Ctrl+D` | copy / duplicate | `chart_copy` / `chart_duplicate` |
| `Ctrl+E` | export as PNG | `chart_export` |
| `Esc` | done | `chart_done` |

## Edit mode (also prompts)

| Key | Action | Name |
|---|---|---|
| `Enter` | confirm, move down | `commit_down` |
| `Tab` | confirm, move right; in a formula: insert the suggested function name | `commit_right` |
| `Esc` | cancel | `cancel` |
| `Left` / `Right` | cursor | `cursor_left` / `cursor_right` |
| `Ctrl+Left` / `Ctrl+Right` | word jump | `cursor_word_left` / `cursor_word_right` |
| `Home` / `End` | line start / end | `cursor_line_start` / `cursor_line_end` |
| `Backspace` / `Delete` | delete | `delete_back` / `delete_forward` |

## Menus

| Key | Action |
|---|---|
| `Left` / `Right` | other menu |
| `Up` / `Down` | choose item |
| `Enter` or the underlined letter | run the item |
| `Esc`, `F10` | close |

With the mouse: click a title to open its menu (again to close it), click an item to run
it; a click elsewhere closes the menu.

**Context menu** (right click on a cell, `Shift+F10` or `<leader> .`, action
`context_menu`): Cut, Copy, Paste, Paste format only, Format painter, Bold, Italic, Underline, Wrap text,
Merge and center, Unmerge cells, Border outline, Borders all, Border bottom, No borders, Format…, Clear formatting, Add
conditional rule…, Insert rows, Insert columns, Delete rows, Delete columns, Edit note…
(`Left`/`Right` close it).

**File**: New, Open…, Save, Save as…, Import…, Export…, Export CSV…, Print to PDF…, Recover
autosave,
Command…, Settings…, Quit
**Edit**: Undo, Redo, Cut, Copy, Paste, Paste content only, Paste format only, Format
painter, Insert rows,
Insert columns, Delete rows, Delete columns, Edit cell, Clear contents, Fill down, Fill
right, Fill down by series, Fill right by series, Find…, Replace…, Find next, Find
previous, Go to…, Go to first cell, Edit note…, Delete note
**Sheet**: New sheet, Rename sheet…, Delete sheet, Move left, Move right, Next sheet,
Previous sheet, Freeze/unfreeze panes, Freeze top row, Freeze first column, Split/unsplit
panes, Next pane, Previous pane
**Format**: Bold, Italic, Underline, Clear formatting, Format…, Ranges…, Add conditional
rule…, Conditional formats…, Column wider, Column narrower, Fit column width, Wrap text,
Merge cells, Merge and center, Unmerge cells, Row taller, Row shorter, Auto row height, Border outline, Borders all, Border bottom, No
borders, Hide rows, Hide columns, Unhide, Unhide all
**Data**: Sort ascending, Sort descending, Sort…, Remove duplicates…, Text to columns…,
Subtotals…, Remove subtotals,
AutoFilter on/off, Filter column…, Clear filters · Format as table…, Convert table to
range, Pivot table…, Edit pivot table…, Refresh pivot tables, Delete pivot table · Group
rows, Group columns, Ungroup rows, Ungroup columns, Collapse group, Expand group · Goal
seek…, Solver…, Calculation options…, Refresh links · Validation…, Pick from list… · New
chart…, Select chart, Edit chart…, Delete chart, Copy chart, Paste chart, Duplicate chart,
Export chart as PNG… · Define name…, Names…

## Dialogs

| Key | Action |
|---|---|
| `Tab` / `Down`, `Shift+Tab` / `Up` | next / previous field |
| `Left` / `Right`, `Space` | change the value |
| typing | text fields; underlined letters jump to a field (Format dialog) |
| `Delete` / `Backspace` | inherit, remove, or delete a character |
| `Shift+Up` / `Shift+Down` | move an entry (range and rule lists) |
| `Insert` (or `n`) | new entry (rule list) |
| `Enter` | OK |
| `Esc` | cancel |

## Command line

`<leader> :` (File › Command…) runs any navigate action by its name:

```
:freeze_top_row
:sort-desc            (- works like _, a unique beginning is enough)
:go_to B7
:find invoice
:save_as ~/plans/2027
:open budget
:rename_sheet Summary
:export_csv out.csv
:print_pdf report      (.pdf is added; print_pdf! overwrites)
:edit_note Check this  (the note of the cursor cell)
:export data.json      (also import data.csv; the format comes from the extension)
:quit!                (! discards unsaved changes; also open!, new_file!, export_csv! overwrites)
```

While typing, the matching names are shown; `Tab` completes.
