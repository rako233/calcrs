# Command reference

Every command of the command line: how to write it, what it does, its arguments and an
example. For functions in formulas see the [function reference](functions.md).

## Using the command line

`:` opens the command line at the bottom of the window (also `<leader> :` or File › Command…).
Type a command and press `Enter`; `Esc` closes it. While you edit a cell, `:` is an ordinary
character. To start a cell entry with `:`, press `Enter` or `F2` first.

- While you type, the names that match are shown. `Tab` completes the name.
- A unique beginning is enough: `:sort_d` does not work, because `sort_descending` and
  `sort_dialog` both start that way, but `:sort_de` does.
- `-` works like `_`, and upper and lower case do not matter: `:Freeze-Top-Row`.
- Commands work on the selected cells, or on the cursor cell when nothing is selected. Use
  [`go_to`](#go_to) to select cells by typing.
- Most commands take no argument; the ones that need input then open a dialog. In the
  descriptions, `[file]` is an argument you may leave out: the command then asks for it. An
  argument is the rest of the line, so it needs no quotes: `:save_as my plan`.
- `[!]` stands for a `!` you may add right after the name, without a space, to skip a check:
  `:quit!` leaves without saving.
- File names without a folder belong to the folder in which calcrs was started. `~/` is your
  home folder.
- [`:help sort`](#help) shows the entries about sorting while you work.
- Every change can be taken back with [`undo`](#undo), as one step, except what is written to
  files.

The keys shown are the defaults. You can give any command [a key of your own](settings.md).

## All commands

- **[Files](#files)**: [`new_file`](#new_file), [`open`](#open), [`save`](#save),
  [`save_as`](#save_as), [`recover_autosave`](#recover_autosave), [`export`](#export),
  [`import`](#import), [`export_csv`](#export_csv), [`print_pdf`](#print_pdf), [`quit`](#quit)
- **[Moving around](#moving-around)**: [`go_to`](#go_to),
  [`move_left`](#move_left-move_right-move_up-move_down),
  [`move_right`](#move_left-move_right-move_up-move_down),
  [`move_up`](#move_left-move_right-move_up-move_down),
  [`move_down`](#move_left-move_right-move_up-move_down), [`page_up`](#page_up-page_down),
  [`page_down`](#page_up-page_down), [`goto_row_start`](#goto_row_start),
  [`goto_first_cell`](#goto_first_cell)
- **[Selecting](#selecting)**: [`select_left`](#select_left-select_right-select_up-select_down),
  [`select_right`](#select_left-select_right-select_up-select_down),
  [`select_up`](#select_left-select_right-select_up-select_down),
  [`select_down`](#select_left-select_right-select_up-select_down),
  [`clear_selection`](#clear_selection)
- **[Editing cells](#editing-cells)**: [`edit_cell`](#edit_cell), [`clear_cell`](#clear_cell),
  [`undo`](#undo), [`redo`](#redo), [`edit_note`](#edit_note), [`delete_note`](#delete_note)
- **[Copying and filling](#copying-and-filling)**: [`copy`](#copy), [`cut`](#cut),
  [`paste`](#paste), [`paste_content`](#paste_content), [`paste_format`](#paste_format),
  [`format_painter`](#format_painter), [`fill_down`](#fill_down), [`fill_right`](#fill_right),
  [`fill_series_down`](#fill_series_down), [`fill_series_right`](#fill_series_right)
- **[Finding](#finding)**: [`find`](#find), [`find_next`](#find_next),
  [`find_previous`](#find_previous), [`replace`](#replace)
- **[Rows and columns](#rows-and-columns)**: [`insert_rows`](#insert_rows),
  [`insert_columns`](#insert_columns), [`delete_rows`](#delete_rows),
  [`delete_columns`](#delete_columns), [`hide_rows`](#hide_rows), [`hide_columns`](#hide_columns),
  [`unhide`](#unhide), [`unhide_all`](#unhide_all), [`widen_column`](#widen_column),
  [`narrow_column`](#narrow_column), [`fit_column`](#fit_column), [`row_taller`](#row_taller),
  [`row_shorter`](#row_shorter), [`row_auto`](#row_auto), [`group_rows`](#group_rows),
  [`group_columns`](#group_columns), [`ungroup_rows`](#ungroup_rows),
  [`ungroup_columns`](#ungroup_columns), [`collapse_group`](#collapse_group),
  [`expand_group`](#expand_group)
- **[Sheets](#sheets)**: [`new_sheet`](#new_sheet), [`rename_sheet`](#rename_sheet),
  [`delete_sheet`](#delete_sheet), [`next_sheet`](#next_sheet-prev_sheet),
  [`prev_sheet`](#next_sheet-prev_sheet), [`move_sheet_left`](#move_sheet_left-move_sheet_right),
  [`move_sheet_right`](#move_sheet_left-move_sheet_right)
- **[Panes](#panes)**: [`freeze_panes`](#freeze_panes), [`freeze_top_row`](#freeze_top_row),
  [`freeze_first_column`](#freeze_first_column), [`split_panes`](#split_panes),
  [`next_pane`](#next_pane-prev_pane), [`prev_pane`](#next_pane-prev_pane)
- **[Formatting](#formatting)**: [`toggle_bold`](#toggle_bold), [`toggle_italic`](#toggle_italic),
  [`toggle_underline`](#toggle_underline), [`toggle_wrap`](#toggle_wrap),
  [`clear_format`](#clear_format), [`format_dialog`](#format_dialog),
  [`range_manager`](#range_manager), [`conditional_formats`](#conditional_formats),
  [`new_conditional_rule`](#new_conditional_rule), [`border_outline`](#border_outline),
  [`border_all`](#border_all), [`border_top`](#border_top-border_bottom-border_left-border_right),
  [`border_bottom`](#border_top-border_bottom-border_left-border_right),
  [`border_left`](#border_top-border_bottom-border_left-border_right),
  [`border_right`](#border_top-border_bottom-border_left-border_right),
  [`border_none`](#border_none), [`merge_cells`](#merge_cells), [`merge_center`](#merge_center),
  [`unmerge_cells`](#unmerge_cells)
- **[Sorting and filtering](#sorting-and-filtering)**: [`sort_ascending`](#sort_ascending),
  [`sort_descending`](#sort_descending), [`sort_dialog`](#sort_dialog), [`autofilter`](#autofilter),
  [`filter_column`](#filter_column), [`clear_filters`](#clear_filters),
  [`remove_duplicates`](#remove_duplicates), [`text_to_columns`](#text_to_columns),
  [`subtotals`](#subtotals), [`remove_subtotals`](#remove_subtotals)
- **[Tables and pivot tables](#tables-and-pivot-tables)**: [`format_table`](#format_table),
  [`convert_to_range`](#convert_to_range), [`new_pivot`](#new_pivot), [`edit_pivot`](#edit_pivot),
  [`refresh_pivots`](#refresh_pivots), [`delete_pivot`](#delete_pivot)
- **[Names, validation and calculation](#names-validation-and-calculation)**:
  [`define_name`](#define_name), [`names`](#names), [`validation`](#validation),
  [`pick_from_list`](#pick_from_list), [`goal_seek`](#goal_seek), [`solver`](#solver),
  [`calculation_options`](#calculation_options), [`refresh_links`](#refresh_links)
- **[Charts](#charts)**: [`new_chart`](#new_chart), [`select_chart`](#select_chart),
  [`edit_chart`](#edit_chart), [`delete_chart`](#delete_chart), [`copy_chart`](#copy_chart),
  [`paste_chart`](#paste_chart), [`duplicate_chart`](#duplicate_chart),
  [`export_chart`](#export_chart)
- **[Help, menus and settings](#help-menus-and-settings)**: [`help`](#help), [`menu`](#menu),
  [`menu_file`](#menu_file-menu_edit-menu_sheet-menu_format-menu_data),
  [`menu_edit`](#menu_file-menu_edit-menu_sheet-menu_format-menu_data),
  [`menu_sheet`](#menu_file-menu_edit-menu_sheet-menu_format-menu_data),
  [`menu_format`](#menu_file-menu_edit-menu_sheet-menu_format-menu_data),
  [`menu_data`](#menu_file-menu_edit-menu_sheet-menu_format-menu_data),
  [`context_menu`](#context_menu), [`settings`](#settings), [`command`](#command)

## Example workbook

The examples use the workbook [`examples/commands.sheet.yaml`](../examples/commands.sheet.yaml),
each one starting from the file as it is. Open it to try them:

```sh
cd examples
calcrs commands.sheet.yaml
```

It opens with the sheet `Sales`:

| | A | B | C | D | E |
|---|---|---|---|---|---|
| 1 | Product | Region | Units | Price | Total |
| 2 | Apples | North | 120 | 1.5 | =C2*D2 |
| 3 | Pears | South | 80 | 2 | =C3*D3 |
| 4 | Plums | North | 45 | 3.2 | =C4*D4 |
| 5 | Apples | South | 60 | 1.5 | =C5*D5 |
| 6 | Pears | North | 100 | 2 | =C6*D6 |

The regions have a list of allowed values, `D4` has a note, and `Units` is a name for `C2:C6`.
Three more sheets follow: `Stock` with a table whose filter hides the plums, `Regions` with
subtotals and row groups, and `Report` with a pivot table and a chart.

A mode such as `SORT` in the examples is the word at the left of the status line.

## Files

### new_file

```
new_file[!]
```

Closes the workbook and starts an empty one. With unsaved changes it only shows a message.

**Key:** `Ctrl+N` · **Menu:** File › New

**Arguments**

- `!` (optional): discard the unsaved changes

**Example**

```
:new_file
```

An empty workbook with one sheet, `Sheet1`.

### open

```
open[!] [file]
```

Opens a workbook in place of the current one. With unsaved changes it only shows a message.

**Key:** `Ctrl+O` · **Menu:** File › Open…

**Arguments**

- `file` (optional): the workbook to open. `~/` is understood, and a name without extension gets
  `.sheet.yaml`. Without it, the command asks for the name
- `!` (optional): discard the unsaved changes

**Example**

```
:open budget
```

Opens the file `budget.sheet.yaml`.

### save

```
save
```

Saves the workbook to its file. A workbook without a file name asks for one, like `save_as`.

**Key:** `Ctrl+S`, `<leader> w` · **Menu:** File › Save

**Arguments:** none

**Example**

```
:go_to B3
:clear_cell
:save
```

The status line shows `Saved commands.sheet.yaml`.

### save_as

```
save_as[!] [file]
```

Saves the workbook under a new name; later saves go to that file too. Another file that exists
already is replaced only after pressing `Enter` once more.

**Key:** `F12` · **Menu:** File › Save as…

**Arguments**

- `file` (optional): the new name. `~/` is understood, and a name without extension gets
  `.sheet.yaml`. Without it, the command asks, starting with the current name
- `!` (optional): with a file name: replace an existing file without asking

**Example**

```
:save_as plan
```

The status line shows `Saved plan.sheet.yaml`.

### recover_autosave

```
recover_autosave
```

Opens the changes that were autosaved before calcrs ended unexpectedly, in place of the current
content and still unsaved. It is refused while there are unsaved changes. See
[Autosave and recovery](data-and-files.md#autosave-and-recovery).

**Key:** `<leader> e r` · **Menu:** File › Recover autosave

**Arguments:** none

**Example**

```
:recover_autosave
```

Without a recovery file, the status line shows `No autosaved changes found`.

### export

```
export[!] [file]
```

Writes cells to a CSV, YAML or JSON file. With a file name it runs directly: it writes the
selection, or the whole sheet when nothing is selected, as computed values; YAML and JSON as a list
of rows. The dialog has more choices (formulas, records). See
[Import and export](data-and-files.md#import-and-export).

**Key:** `<leader> e e` · **Menu:** File › Export…

**Arguments**

- `file` (optional): the file to write. Its extension gives the format: `.csv`, `.yaml`, `.yml` or
  `.json`. Without it, the Export dialog opens
- `!` (optional): replace an existing file; without it, an existing file is refused

**Example**

```
:go_to A1:C6
:export units.json
```

Writes the first three columns. The status line shows
`Exported A1:C6 of 'Sales' to units.json (json)`.

### import

```
import [file]
```

Reads a CSV, YAML or JSON file. With a file name it runs directly: the data is put in at the cursor
and replaces what is there. The dialog can also import into a new sheet and set the CSV delimiter.
See [Import and export](data-and-files.md#import-and-export).

**Key:** `<leader> e i` · **Menu:** File › Import…

**Arguments**

- `file` (optional): the file to read. Its extension gives the format: `.csv`, `.yaml`, `.yml` or
  `.json`. Without it, the Import dialog opens

**Example**

```
:new_sheet
:import prices.csv
```

Reads a file `prices.csv` into a new sheet, from `A1` on, and selects the imported cells.

### export_csv

```
export_csv[!] [file]
```

Writes the values of the whole active sheet as CSV, whatever is selected. An existing file is
replaced only after pressing `Enter` once more. See
[CSV export](data-and-files.md#csv-export-quick).

**Key:** `<leader> e c` · **Menu:** File › Export CSV…

**Arguments**

- `file` (optional): the file to write; a name without extension gets `.csv`. Without it, the
  command asks and suggests a name
- `!` (optional): with a file name: replace an existing file without asking

**Example**

```
:export_csv sales
```

The status line shows `Exported sheet 'Sales' to sales.csv`.

### print_pdf

```
print_pdf[!] [file]
```

Prints to a PDF file. With a file name it prints directly, with the page setup stored in the sheet:
the selection, otherwise the print area of the sheet, otherwise all used cells. An existing file is
replaced only after pressing `Enter` once more. See
[Printing to PDF](data-and-files.md#printing-to-pdf).

**Key:** `<leader> e p` · **Menu:** File › Print to PDF…

**Arguments**

- `file` (optional): the PDF file; a name without extension gets `.pdf`. Without it, the Print
  dialog opens
- `!` (optional): with a file name: replace an existing file without asking

**Example**

```
:go_to A1:C6
:print_pdf sales
```

The status line shows `Printed A1:C6 to sales.pdf (1 page)`.

### quit

```
quit[!]
```

Ends calcrs. With unsaved changes it only shows a message.

**Key:** `Ctrl+Q`, `<leader> q` · **Menu:** File › Quit

**Arguments**

- `!` (optional): discard the unsaved changes

**Example**

```
:go_to B3
:clear_cell
:quit
```

Nothing is lost: the status line shows `Unsaved changes: use quit! to discard them`. `:quit!` ends
calcrs without saving.

## Moving around

### go_to

```
go_to [target]
```

Moves the cursor to a cell, or selects a range.

**Key:** `Ctrl+G` · **Menu:** Edit › Go to…

**Arguments**

- `target` (optional): a cell (`B7`), a range (`A1:C5`), either on another sheet (`Stock!B2`,
  `'My Sheet'!A1:B3`), or a [name](formulas.md#named-ranges). Without it, the command asks

**Example**

```
:go_to Stock!B2
```

Shows the sheet `Stock` with the cursor on `B2`. `:go_to Units` selects the cells with that name.

### move_left, move_right, move_up, move_down

```
move_left
move_right
move_up
move_down
```

Move the cursor one cell and end the selection. Hidden rows and columns are skipped; at the edge of
the sheet the cursor stays.

- `move_left`: **Key:** `Left`, `Shift+Tab`
- `move_right`: **Key:** `Right`, `Tab`
- `move_up`: **Key:** `Up`
- `move_down`: **Key:** `Down`

**Arguments:** none

**Example**

```
:go_to B2
:move_right
:move_down
```

The cursor is on `C3`.

### page_up, page_down

```
page_up
page_down
```

Move the cursor one screen up or down and end the selection.

- `page_up`: **Key:** `PageUp`
- `page_down`: **Key:** `PageDown`

**Arguments:** none

**Example**

```
:page_down
:page_up
```

Down one screen and back again, with the cursor on `A1`.

### goto_row_start

```
goto_row_start
```

Moves the cursor to column A of its row and ends the selection.

**Key:** `Home`

**Arguments:** none

**Example**

```
:go_to D4
:goto_row_start
```

The cursor is on `A4`.

### goto_first_cell

```
goto_first_cell
```

Moves the cursor to A1 and ends the selection.

**Key:** `Ctrl+Home`, `<leader> g` · **Menu:** Edit › Go to first cell

**Arguments:** none

**Example**

```
:go_to D4
:goto_first_cell
```

The cursor is on `A1`.

## Selecting

### select_left, select_right, select_up, select_down

```
select_left
select_right
select_up
select_down
```

Extend the selection by one cell in that direction, or start one at the cursor. To select a larger
range, `go_to` is shorter.

- `select_left`: **Key:** `Shift+Left`
- `select_right`: **Key:** `Shift+Right`
- `select_up`: **Key:** `Shift+Up`
- `select_down`: **Key:** `Shift+Down`

**Arguments:** none

**Example**

```
:go_to B2
:select_right
:select_down
```

`B2:C3` is selected.

### clear_selection

```
clear_selection
```

Ends the selection; the cursor stays. While the format painter is active, it cancels that instead.

**Key:** `Esc`

**Arguments:** none

**Example**

```
:go_to B2:C3
:clear_selection
```

Nothing is selected, with the cursor on `B2`.

## Editing cells

### edit_cell

```
edit_cell
```

Opens the content of the cursor cell for editing. While the format painter is active, it paints the
selected cells instead.

**Key:** `Enter`, `F2` · **Menu:** Edit › Edit cell

**Arguments:** none

**Example**

```
:go_to E2
:edit_cell
```

The edit line holds `=C2*D2` (mode `EDIT`).

### clear_cell

```
clear_cell
```

Clears the contents of the selected cells. Formats and notes stay.

**Key:** `Delete` · **Menu:** Edit › Clear contents

**Arguments:** none

**Example**

```
:go_to C2:C3
:clear_cell
```

Both cells are empty, so `E2` shows `0`.

### undo

```
undo
```

Takes back the last change and moves the cursor to where it was. Repeat it to go further back.

**Key:** `Ctrl+Z` · **Menu:** Edit › Undo

**Arguments:** none

**Example**

```
:go_to C2
:clear_cell
:undo
```

`C2` shows `120` again.

### redo

```
redo
```

Does the change again that `undo` took back last. It is no longer possible after a new change.

**Key:** `Ctrl+Y` · **Menu:** Edit › Redo

**Arguments:** none

**Example**

```
:go_to C2
:clear_cell
:undo
:redo
```

`C2` is empty again, and `E2` shows `0`.

### edit_note

```
edit_note [text]
```

Sets the note of the cursor cell. See [Notes](editing.md#notes).

**Key:** `<leader> k e` · **Menu:** Edit › Edit note…

**Arguments**

- `text` (optional): the note; it replaces an existing one. Without it, the command asks, starting
  with the current note

**Example**

```
:go_to C4
:edit_note Count again in June
```

`C4` gets a red mark, and the status line shows the note.

### delete_note

```
delete_note
```

Deletes the note of the cursor cell.

**Key:** `<leader> k d` · **Menu:** Edit › Delete note

**Arguments:** none

**Example**

```
:go_to D4
:delete_note
```

The status line shows `Note of D4 deleted`.

## Copying and filling

### copy

```
copy
```

Copies the selected cells with their formats, also as text to the system clipboard.

**Key:** `Ctrl+C` · **Menu:** Edit › Copy

**Arguments:** none

**Example**

```
:go_to A1:A6
:copy
```

The status line shows `Copied A1:A6`.

### cut

```
cut
```

Marks the selected cells to be moved by the next `paste`. Nothing changes before that.

**Key:** `Ctrl+X` · **Menu:** Edit › Cut

**Arguments:** none

**Example**

```
:go_to A1:A6
:cut
```

The status line shows `Cut A1:A6`.

### paste

```
paste
```

Pastes the copied cells, content and format, with the top left at the cursor. A single copied cell
fills the whole selection. Relative references in copied formulas are adjusted. After `cut`, the
cells are moved, and formulas that point at them follow.

**Key:** `Ctrl+V`, `<leader> v v` · **Menu:** Edit › Paste

**Arguments:** none

**Example**

```
:go_to E2
:copy
:go_to F3
:paste
```

The formula arrives as `=D3*E3`, so `F3` shows `320`.

### paste_content

```
paste_content
```

Pastes like `paste`, but only the contents; the target cells keep their formats.

**Key:** `<leader> v c` · **Menu:** Edit › Paste content only

**Arguments:** none

**Example**

```
:go_to A1
:copy
:go_to G1
:paste_content
```

`G1` shows `Product`, but not in bold.

### paste_format

```
paste_format
```

Pastes only the formats of the copied cells; the target cells keep their contents.

**Key:** `<leader> v f` · **Menu:** Edit › Paste format only

**Arguments:** none

**Example**

```
:go_to A1
:copy
:go_to A2:A6
:paste_format
```

The product names become bold.

### format_painter

```
format_painter
```

Takes the formats of the selected cells and waits for the target: select it and press `Enter` (or
run `edit_cell`). `Esc` cancels. The clipboard is left alone.

**Key:** `<leader> v p` · **Menu:** Edit › Format painter

**Arguments:** none

**Example**

```
:go_to A1
:format_painter
:go_to A2:A6
:edit_cell
```

The product names become bold; the status line shows `Formats painted`.

### fill_down

```
fill_down
```

Copies the first row of the selection, content and cell format, into its other rows. With only one
row selected, the row above is copied into it. Relative references are adjusted.

**Key:** `Ctrl+D` · **Menu:** Edit › Fill down

**Arguments:** none

**Example**

```
:go_to E2:E7
:fill_down
```

`E7` gets the formula `=C7*D7` and shows `0`.

### fill_right

```
fill_right
```

Copies the first column of the selection, content and cell format, into its other columns. With only
one column selected, the column to its left is copied into it. Relative references are adjusted.

**Key:** `Ctrl+R` · **Menu:** Edit › Fill right

**Arguments:** none

**Example**

```
:go_to A2:B2
:fill_right
```

`B2` shows `Apples`.

### fill_series_down

```
fill_series_down
```

Continues the values at the top of each selected column into the empty cells below them: numbers,
dates, names of days and months, texts with a number. See [Fill](editing.md#fill).

**Key:** `<leader> n d` · **Menu:** Edit › Fill down by series

**Arguments:** none

**Example**

```
:go_to D2:D8
:fill_series_down
```

Only `D7` and `D8` are empty. They continue the trend of the five prices: `D7` shows `2.19`.

### fill_series_right

```
fill_series_right
```

Continues the values at the left of each selected row into the empty cells after them, like
`fill_series_down`.

**Key:** `<leader> n r` · **Menu:** Edit › Fill right by series

**Arguments:** none

**Example**

```
:go_to C3:G3
:fill_series_right
```

`F3` and `G3` are filled. A formula is among the start values, so they are repeated: `F3` shows
`80`.

## Finding

### find

```
find [text]
```

Moves to the next cell whose content or shown value contains the text, in all sheets. Upper and
lower case do not matter.

**Key:** `Ctrl+F` · **Menu:** Edit › Find…

**Arguments**

- `text` (optional): the text to find. Without it, the command asks, starting with the last text

**Example**

```
:find pears
```

The cursor is on `A3`; the status line shows `"pears": 1 of 5 (Sales)`.

### find_next

```
find_next
```

Moves to the next match of the last `find`, after the last one to the first again.

**Key:** `F3` · **Menu:** Edit › Find next

**Arguments:** none

**Example**

```
:find pears
:find_next
```

The cursor is on `A6`.

### find_previous

```
find_previous
```

Moves to the match before, from the first one to the last.

**Key:** `Shift+F3` · **Menu:** Edit › Find previous

**Arguments:** none

**Example**

```
:find pears
:find_previous
```

The last match, with the cursor on `B3` of the sheet `Report`: a formula there contains the text.

### replace

```
replace
```

Opens the Find and Replace dialog, with the last search text. See
[Find and replace](editing.md#find-and-replace).

**Key:** `<leader> /` · **Menu:** Edit › Replace…

**Arguments:** none

**Example**

```
:go_to A1:A6
:replace
```

The dialog opens for the selected cells (mode `REPLACE`).

## Rows and columns

### insert_rows

```
insert_rows
```

Inserts as many empty rows as are selected, above the selection. Formulas, formats and charts move
along.

**Key:** `<leader> + r` · **Menu:** Edit › Insert rows

**Arguments:** none

**Example**

```
:go_to A2:A3
:insert_rows
```

Two empty rows above the apples: `A4` shows `Apples`.

### insert_columns

```
insert_columns
```

Inserts as many empty columns as are selected, left of the selection. Formulas, formats and charts
move along.

**Key:** `<leader> + c` · **Menu:** Edit › Insert columns

**Arguments:** none

**Example**

```
:go_to B1
:insert_columns
```

An empty column B: `C1` shows `Region`.

### delete_rows

```
delete_rows
```

Deletes the selected rows. Formulas that point to a deleted cell show `#REF!`.

**Key:** `<leader> - r` · **Menu:** Edit › Delete rows

**Arguments:** none

**Example**

```
:go_to A2:A3
:delete_rows
```

`A2` shows `Plums`.

### delete_columns

```
delete_columns
```

Deletes the selected columns. Formulas that point to a deleted cell show `#REF!`.

**Key:** `<leader> - c` · **Menu:** Edit › Delete columns

**Arguments:** none

**Example**

```
:go_to B1
:delete_columns
```

The regions are gone: `B1` shows `Units`.

### hide_rows

```
hide_rows
```

Hides the selected rows. Formulas still use them.

**Key:** `<leader> z r` · **Menu:** Format › Hide rows

**Arguments:** none

**Example**

```
:go_to A3:A4
:hide_rows
```

Rows 3 and 4 disappear; the cursor is on `A5`.

### hide_columns

```
hide_columns
```

Hides the selected columns. Formulas still use them.

**Key:** `<leader> z c` · **Menu:** Format › Hide columns

**Arguments:** none

**Example**

```
:go_to C1:D1
:hide_columns
```

Columns C and D disappear; the cursor is on `E1`.

### unhide

```
unhide
```

Shows the hidden rows and columns inside the selection, so select around them.

**Key:** `<leader> z u` · **Menu:** Format › Unhide

**Arguments:** none

**Example**

```
:go_to A3:A4
:hide_rows
:go_to A2:A5
:unhide
```

Rows 3 and 4 are back.

### unhide_all

```
unhide_all
```

Shows all rows and columns of the sheet that were hidden by hand. Rows hidden by a filter or a
collapsed group stay hidden.

**Key:** `<leader> z a` · **Menu:** Format › Unhide all

**Arguments:** none

**Example**

```
:go_to C1:D1
:hide_columns
:unhide_all
```

Columns C and D are back.

### widen_column

```
widen_column
```

Makes the selected columns one character wider.

**Key:** `<leader> c l` · **Menu:** Format › Column wider

**Arguments:** none

**Example**

```
:go_to A1:B1
:widen_column
```

Columns A and B are 11 characters wide instead of 10.

### narrow_column

```
narrow_column
```

Makes the selected columns one character narrower.

**Key:** `<leader> c h` · **Menu:** Format › Column narrower

**Arguments:** none

**Example**

```
:go_to C1
:narrow_column
```

Column C is 9 characters wide.

### fit_column

```
fit_column
```

Makes the selected columns as wide as their longest value. An empty column gets the standard width.

**Key:** `<leader> c f` · **Menu:** Format › Fit column width

**Arguments:** none

**Example**

```
:go_to A1:E1
:fit_column
```

All five columns get narrower; column A is 8 characters wide, for `Product` and a space.

### row_taller

```
row_taller
```

Makes the selected rows one line taller, at most 20 lines.

**Key:** `<leader> c t` · **Menu:** Format › Row taller

**Arguments:** none

**Example**

```
:go_to A1
:row_taller
```

Row 1 is two lines high.

### row_shorter

```
row_shorter
```

Makes the selected rows one line shorter, at least one line.

**Key:** `<leader> c s` · **Menu:** Format › Row shorter

**Arguments:** none

**Example**

```
:go_to A1
:row_taller
:row_shorter
```

Row 1 is one line high again.

### row_auto

```
row_auto
```

Gives the selected rows their automatic height again: one line, or as many as wrapped text needs.

**Key:** `<leader> c a` · **Menu:** Format › Auto row height

**Arguments:** none

**Example**

```
:go_to A1
:row_taller
:row_auto
```

Row 1 is one line high.

### group_rows

```
group_rows
```

Groups the selected rows, so they can be collapsed. A group may lie inside another one. See
[Grouping rows and columns](editing.md#grouping-rows-and-columns-outline).

**Key:** `<leader> z g` · **Menu:** Data › Group rows

**Arguments:** none

**Example**

```
:go_to A2:A4
:group_rows
```

The status line shows `Grouped rows 2-4`.

### group_columns

```
group_columns
```

Groups the selected columns, so they can be collapsed.

**Key:** `<leader> z G` · **Menu:** Data › Group columns

**Arguments:** none

**Example**

```
:go_to C1:D1
:group_columns
```

The status line shows `Grouped columns C-D`.

### ungroup_rows

```
ungroup_rows
```

Removes the innermost row group at the cursor. The rows stay.

**Key:** `<leader> z x` · **Menu:** Data › Ungroup rows

**Arguments:** none

**Example**

```
:go_to Regions!A2
:ungroup_rows
```

Rows 2 and 3 are no longer a group of their own; the group of rows 2 to 6 stays.

### ungroup_columns

```
ungroup_columns
```

Removes the innermost column group at the cursor. The columns stay.

**Key:** `<leader> z X` · **Menu:** Data › Ungroup columns

**Arguments:** none

**Example**

```
:go_to C1:D1
:group_columns
:ungroup_columns
```

The status line shows `Ungrouped`.

### collapse_group

```
collapse_group
```

Hides the innermost group at the cursor, rows first, then columns. The cursor moves behind it.

**Key:** `<leader> z -` · **Menu:** Data › Collapse group

**Arguments:** none

**Example**

```
:go_to Regions!A2
:collapse_group
```

Rows 2 and 3 are hidden, with the cursor on `A4`, their subtotal.

### expand_group

```
expand_group
```

Shows the collapsed group that ends right before the cursor.

**Key:** `<leader> z +` · **Menu:** Data › Expand group

**Arguments:** none

**Example**

```
:go_to Regions!A2
:collapse_group
:expand_group
```

Rows 2 and 3 are visible again.

## Sheets

### new_sheet

```
new_sheet
```

Adds an empty sheet at the end and shows it.

**Key:** `Shift+F11`, `<leader> s n` · **Menu:** Sheet › New sheet

**Arguments:** none

**Example**

```
:new_sheet
```

The new sheet is called `Sheet1`, the first free name of that kind.

### rename_sheet

```
rename_sheet [name]
```

Renames the active sheet. Formulas that use the old name are changed.

**Key:** `<leader> s r` · **Menu:** Sheet › Rename sheet…

**Arguments**

- `name` (optional): the new name; no other sheet may have it. Without it, the command asks,
  starting with the current name

**Example**

```
:rename_sheet Sales 2026
```

The formulas of the sheet `Report` now read `'Sales 2026'!…`.

### delete_sheet

```
delete_sheet
```

Deletes the active sheet without a question; `undo` brings it back. Formulas that use it show
`#REF!`. The last sheet cannot be deleted.

**Key:** `<leader> s d` · **Menu:** Sheet › Delete sheet

**Arguments:** none

**Example**

```
:go_to Stock!A1
:delete_sheet
```

The status line shows `Deleted sheet 'Stock' (Ctrl+Z restores it)`.

### next_sheet, prev_sheet

```
next_sheet
prev_sheet
```

Show the next or the previous sheet, from the last one to the first and back.

- `next_sheet`: **Key:** `Ctrl+PageDown`, `<leader> s l` · **Menu:** Sheet › Next sheet
- `prev_sheet`: **Key:** `Ctrl+PageUp`, `<leader> s h` · **Menu:** Sheet › Previous sheet

**Arguments:** none

**Example**

```
:next_sheet
:next_sheet
:prev_sheet
```

The sheet `Stock`.

### move_sheet_left, move_sheet_right

```
move_sheet_left
move_sheet_right
```

Move the active sheet one place to the left or right among the tabs.

- `move_sheet_left`: **Key:** `Ctrl+Shift+PageUp`, `<leader> s H` · **Menu:** Sheet › Move left
- `move_sheet_right`: **Key:** `Ctrl+Shift+PageDown`, `<leader> s L` · **Menu:** Sheet › Move right

**Arguments:** none

**Example**

```
:go_to Report!A1
:move_sheet_left
```

`Report` now stands before `Regions`.

## Panes

### freeze_panes

```
freeze_panes
```

Keeps the rows above and the columns left of the cursor on screen while the rest scrolls. When
something is frozen already, it is released. See [Frozen panes](editing.md#frozen-panes).

**Key:** `<leader> s f` · **Menu:** Sheet › Freeze/unfreeze panes

**Arguments:** none

**Example**

```
:go_to B2
:freeze_panes
```

The status line shows `Frozen row 1 and column A`.

### freeze_top_row

```
freeze_top_row
```

Keeps row 1 on screen, and nothing else.

**Key:** `<leader> s t` · **Menu:** Sheet › Freeze top row

**Arguments:** none

**Example**

```
:freeze_top_row
```

The status line shows `Frozen row 1`.

### freeze_first_column

```
freeze_first_column
```

Keeps column A on screen, and nothing else.

**Key:** `<leader> s c` · **Menu:** Sheet › Freeze first column

**Arguments:** none

**Example**

```
:freeze_first_column
```

The status line shows `Frozen column A`.

### split_panes

```
split_panes
```

Splits the window above and left of the cursor into parts that scroll on their own, or removes the
split. See [Split panes](editing.md#split-panes).

**Key:** `<leader> s s` · **Menu:** Sheet › Split/unsplit panes

**Arguments:** none

**Example**

```
:go_to C4
:split_panes
```

The window has four panes; the status line shows `Split; F6 switches panes`.

### next_pane, prev_pane

```
next_pane
prev_pane
```

Go to the next or previous part of a split window. Each pane keeps its own cursor.

- `next_pane`: **Key:** `F6` · **Menu:** Sheet › Next pane
- `prev_pane`: **Key:** `Shift+F6` · **Menu:** Sheet › Previous pane

**Arguments:** none

**Example**

```
:go_to C4
:split_panes
:next_pane
```

The cursor is in the top left pane, on `A1`.

## Formatting

### toggle_bold

```
toggle_bold
```

Switches bold on or off for the selected cells. When the cursor cell is bold, all of them become not
bold, otherwise all become bold.

**Key:** `Ctrl+B`, `<leader> b` · **Menu:** Format › Bold

**Arguments:** none

**Example**

```
:go_to A2:A6
:toggle_bold
```

The product names become bold.

### toggle_italic

```
toggle_italic
```

Switches italic on or off for the selected cells; the cursor cell decides, like for bold.

**Key:** `<leader> i` · **Menu:** Format › Italic

**Arguments:** none

**Example**

```
:go_to E2:E6
:toggle_italic
```

The totals become italic.

### toggle_underline

```
toggle_underline
```

Switches underline on or off for the selected cells; the cursor cell decides, like for bold.

**Key:** `Ctrl+U`, `<leader> u` · **Menu:** Format › Underline

**Arguments:** none

**Example**

```
:go_to A1:E1
:toggle_underline
```

The headers are underlined.

### toggle_wrap

```
toggle_wrap
```

Switches wrapped text on or off for the selected cells: long text breaks into lines, and the row
grows. The cursor cell decides, like for bold.

**Key:** `<leader> c w` · **Menu:** Format › Wrap text

**Arguments:** none

**Example**

```
:go_to Report!B1
:narrow_column
:narrow_column
:narrow_column
:toggle_wrap
```

The header `Sum of Units` no longer fits its column and breaks into two lines.

### clear_format

```
clear_format
```

Removes the formats of the selected cells. Formats of ranges and of the sheet stay, and so do the
contents.

**Key:** `<leader> x` · **Menu:** Format › Clear formatting

**Arguments:** none

**Example**

```
:go_to A1:E1
:clear_format
```

The headers are no longer bold.

### format_dialog

```
format_dialog
```

Opens the Format dialog with all attributes: colors, alignment, number formats, borders. See
[Formatting](formatting.md).

**Key:** `<leader> f` · **Menu:** Format › Format…

**Arguments:** none

**Example**

```
:go_to D2:D6
:format_dialog
```

The dialog opens for the prices (mode `FORMAT`).

### range_manager

```
range_manager
```

Opens the list of the sheet's range formats, to edit, reorder or remove them.

**Key:** `<leader> r` · **Menu:** Format › Ranges…

**Arguments:** none

**Example**

```
:range_manager
```

The list opens (mode `RANGES`).

### conditional_formats

```
conditional_formats
```

Opens the list of the sheet's conditional formatting rules. See
[Conditional formatting](conditional-formatting.md).

**Key:** `<leader> h h` · **Menu:** Format › Conditional formats…

**Arguments:** none

**Example**

```
:conditional_formats
```

The list opens (mode `CONDITIONAL`).

### new_conditional_rule

```
new_conditional_rule
```

Opens the dialog for a new conditional formatting rule, for the selected cells.

**Key:** `<leader> h n` · **Menu:** Format › Add conditional rule…

**Arguments:** none

**Example**

```
:go_to C2:C6
:new_conditional_rule
```

The dialog opens with the range `C2:C6` (mode `RULE`).

### border_outline

```
border_outline
```

Draws a border around the selection.

**Key:** `<leader> t o` · **Menu:** Format › Border outline

**Arguments:** none

**Example**

```
:go_to A1:E6
:border_outline
```

A frame around the whole table.

### border_all

```
border_all
```

Draws borders on all sides of every selected cell.

**Key:** `<leader> t a` · **Menu:** Format › Borders all

**Arguments:** none

**Example**

```
:go_to A1:E6
:border_all
```

A grid of lines in the table.

### border_top, border_bottom, border_left, border_right

```
border_top
border_bottom
border_left
border_right
```

Draw a border along that edge of the selection. Borders that are there already stay.

- `border_top`: **Key:** `<leader> t t`
- `border_bottom`: **Key:** `<leader> t b` · **Menu:** Format › Border bottom
- `border_left`: **Key:** `<leader> t l`
- `border_right`: **Key:** `<leader> t r`

**Arguments:** none

**Example**

```
:go_to A1:E1
:border_bottom
```

A line below the headers.

### border_none

```
border_none
```

Removes the borders of the selected cells.

**Key:** `<leader> t n` · **Menu:** Format › No borders

**Arguments:** none

**Example**

```
:go_to A1:E6
:border_all
:border_none
```

The table has no lines again.

### merge_cells

```
merge_cells
```

Merges the selected cells into one. Only the value of the top left cell is kept. See
[Merged cells](formatting.md#merged-cells).

**Key:** `<leader> l m` · **Menu:** Format › Merge cells

**Arguments:** none

**Example**

```
:go_to G1:H2
:merge_cells
```

The status line shows `Merged G1:H2`.

### merge_center

```
merge_center
```

Merges the selected cells like `merge_cells` and centers the value.

**Key:** `<leader> l c` · **Menu:** Format › Merge and center

**Arguments:** none

**Example**

```
:go_to A1:B1
:merge_center
```

The status line shows `Merged A1:B1; kept the top-left value (1 other value(s) removed)`.

### unmerge_cells

```
unmerge_cells
```

Splits the merged cells that the selection touches. The value stays in the top left cell.

**Key:** `<leader> l u` · **Menu:** Format › Unmerge cells

**Arguments:** none

**Example**

```
:go_to G1:H2
:merge_cells
:unmerge_cells
```

The status line shows `Cells unmerged`.

## Sorting and filtering

### sort_ascending

```
sort_ascending
```

Sorts rows by the column of the cursor, smallest value first: the selected rows, or the table around
the cursor without its header row. See [Sorting](data-and-files.md#sorting).

**Key:** `<leader> d a` · **Menu:** Data › Sort ascending

**Arguments:** none

**Example**

```
:go_to C1
:sort_ascending
```

The plums have the fewest units: `A2` shows `Plums`.

### sort_descending

```
sort_descending
```

Sorts rows like `sort_ascending`, largest value first.

**Key:** `<leader> d d` · **Menu:** Data › Sort descending

**Arguments:** none

**Example**

```
:go_to C1
:sort_descending
```

`C2` shows `120` and `C6` shows `45`.

### sort_dialog

```
sort_dialog
```

Opens the Sort dialog, to sort by up to three columns.

**Key:** `<leader> d s` · **Menu:** Data › Sort…

**Arguments:** none

**Example**

```
:go_to A1
:sort_dialog
```

The dialog opens for the table (mode `SORT`).

### autofilter

```
autofilter
```

Switches the AutoFilter on for the selection or the table around the cursor, or off again. See
[AutoFilter](data-and-files.md#autofilter).

**Key:** `<leader> a a` · **Menu:** Data › AutoFilter on/off

**Arguments:** none

**Example**

```
:go_to A1
:autofilter
```

The headers get a `▾`.

### filter_column

```
filter_column
```

Opens the filter for the column of the cursor, to choose which values are shown. The sheet needs an
AutoFilter.

**Key:** `<leader> a f` · **Menu:** Data › Filter column…

**Arguments:** none

**Example**

```
:go_to B1
:autofilter
:filter_column
```

The filter of the regions opens (mode `FILTER`).

### clear_filters

```
clear_filters
```

Shows all rows again; the AutoFilter stays on.

**Key:** `<leader> a x` · **Menu:** Data › Clear filters

**Arguments:** none

**Example**

```
:go_to Stock!A1
:clear_filters
```

The hidden row of the plums is back; the status line shows `All rows shown`.

### remove_duplicates

```
remove_duplicates
```

Opens the dialog that removes repeated rows from the selection or the table around the cursor. See
[Remove duplicates](data-and-files.md#remove-duplicates).

**Key:** `<leader> d u` · **Menu:** Data › Remove duplicates…

**Arguments:** none

**Example**

```
:go_to A1
:remove_duplicates
```

The dialog opens for the table (mode `DUPLICATES`).

### text_to_columns

```
text_to_columns
```

Opens the dialog that splits the texts of one column into several columns. See
[Text to columns](data-and-files.md#text-to-columns).

**Key:** `<leader> d t` · **Menu:** Data › Text to columns…

**Arguments:** none

**Example**

```
:go_to A2:A6
:text_to_columns
```

The dialog opens for the product names (mode `SPLIT`).

### subtotals

```
subtotals
```

Opens the dialog that adds subtotal rows to a sorted list. See
[Subtotals](data-and-files.md#subtotals).

**Key:** `<leader> d +` · **Menu:** Data › Subtotals…

**Arguments:** none

**Example**

```
:go_to B1
:sort_ascending
:subtotals
```

The dialog opens for the list, sorted by region (mode `SUBTOTALS`).

### remove_subtotals

```
remove_subtotals
```

Deletes the subtotal rows of the selection or the list around the cursor, together with its row
groups.

**Key:** `<leader> d -` · **Menu:** Data › Remove subtotals

**Arguments:** none

**Example**

```
:go_to Regions!A1
:remove_subtotals
```

The status line shows `Removed 3 subtotal row(s)`.

## Tables and pivot tables

### format_table

```
format_table
```

Opens the dialog that makes a table of the selection or the cells around the cursor. In a table, it
opens that table's settings. See [Tables](data-and-files.md#tables).

**Key:** `<leader> d b` · **Menu:** Data › Format as table…

**Arguments:** none

**Example**

```
:go_to Sales!A1
:format_table
```

The dialog opens for `A1:E6` (mode `TABLE`).

### convert_to_range

```
convert_to_range
```

Turns the table at the cursor into ordinary cells. The contents stay.

**Key:** `<leader> d n` · **Menu:** Data › Convert table to range

**Arguments:** none

**Example**

```
:go_to Stock!A1
:convert_to_range
```

The status line shows `Table Stock converted to a range`.

### new_pivot

```
new_pivot
```

Opens the dialog for a new pivot table of the selection or the cells around the cursor. See
[Pivot tables](data-and-files.md#pivot-tables).

**Key:** `<leader> j n` · **Menu:** Data › Pivot table…

**Arguments:** none

**Example**

```
:go_to Sales!A1
:new_pivot
```

The dialog opens with the source `A1:E6` (mode `PIVOT`).

### edit_pivot

```
edit_pivot
```

Opens the settings of the pivot table at the cursor.

**Key:** `<leader> j e` · **Menu:** Data › Edit pivot table…

**Arguments:** none

**Example**

```
:go_to Report!A1
:edit_pivot
```

The dialog opens for the pivot table of the units (mode `PIVOT`).

### refresh_pivots

```
refresh_pivots
```

Builds all pivot tables of the workbook again, for new products or regions in the source.

**Key:** `<leader> j r` · **Menu:** Data › Refresh pivot tables

**Arguments:** none

**Example**

```
:refresh_pivots
```

The status line shows `1 pivot table(s) refreshed`.

### delete_pivot

```
delete_pivot
```

Deletes the pivot table at the cursor with its cells. The source stays.

**Key:** `<leader> j d` · **Menu:** Data › Delete pivot table

**Arguments:** none

**Example**

```
:go_to Report!A1
:delete_pivot
```

The status line shows `Pivot table deleted`.

## Names, validation and calculation

### define_name

```
define_name
```

Opens the dialog that gives the selected cells a name for use in formulas. See
[Named ranges](formulas.md#named-ranges).

**Key:** `<leader> y n` · **Menu:** Data › Define name…

**Arguments:** none

**Example**

```
:go_to D2:D6
:define_name
```

The dialog opens for `Sales!$D$2:$D$6` (mode `NAME`).

### names

```
names
```

Opens the list of all names, to edit or delete them.

**Key:** `<leader> y y` · **Menu:** Data › Names…

**Arguments:** none

**Example**

```
:names
```

The list opens with the name `Units` (mode `NAMES`).

### validation

```
validation
```

Opens the dialog for the values that the selected cells accept, or the rule that the cursor cell
already has. See [Data validation](data-and-files.md#data-validation).

**Key:** `<leader> d v` · **Menu:** Data › Validation…

**Arguments:** none

**Example**

```
:go_to B2
:validation
```

The dialog opens with the list of regions (mode `VALIDATION`).

### pick_from_list

```
pick_from_list
```

Shows the allowed values of the cursor cell to pick one. The cell needs a validation rule with a
list.

**Key:** `<leader> d l` · **Menu:** Data › Pick from list…

**Arguments:** none

**Example**

```
:go_to B2
:pick_from_list
```

`North` and `South` are offered (mode `PICK`).

### goal_seek

```
goal_seek
```

Opens the dialog that finds the input for which a formula gives a wanted result. See
[Goal seek](data-and-files.md#goal-seek).

**Key:** `<leader> d g` · **Menu:** Data › Goal seek…

**Arguments:** none

**Example**

```
:go_to E2
:goal_seek
```

The dialog opens for the formula in `E2` (mode `GOAL SEEK`).

### solver

```
solver
```

Opens the solver, which changes several cells to make a formula as large or small as possible, or
equal to a value. See [Solver](data-and-files.md#solver).

**Key:** `<leader> d o` · **Menu:** Data › Solver…

**Arguments:** none

**Example**

```
:solver
```

The dialog opens (mode `SOLVER`).

### calculation_options

```
calculation_options
```

Opens the options for iterative calculation, which allows formulas that depend on themselves. See
[Iterative calculation](formulas.md#iterative-calculation).

**Key:** `<leader> d c` · **Menu:** Data › Calculation options…

**Arguments:** none

**Example**

```
:calculation_options
```

The dialog opens (mode `CALCULATION`).

### refresh_links

```
refresh_links
```

Reads the workbooks again that formulas link to, and calculates. See
[Links to other workbooks](formulas.md#links-to-other-workbooks).

**Key:** `<leader> d x` · **Menu:** Data › Refresh links

**Arguments:** none

**Example**

```
:refresh_links
```

This workbook has no links: the status line shows `Reloaded 0 linked workbook(s)`.

## Charts

Commands for "the chart at the cursor" take the chart whose area covers the cursor cell. Except for
`delete_chart`, they take the first chart of the sheet when there is none. See [Charts](charts.md).

### new_chart

```
new_chart
```

Opens the dialog for a new chart of the selection or the cells around the cursor.

**Key:** `<leader> p n` · **Menu:** Data › New chart…

**Arguments:** none

**Example**

```
:go_to Stock!A1:B5
:new_chart
```

The dialog opens for the stock (mode `CHART SETUP`).

### select_chart

```
select_chart
```

Selects the chart at the cursor, to move it with the arrow keys and resize it with `Shift` and the
arrow keys.

**Key:** `<leader> p s` · **Menu:** Data › Select chart

**Arguments:** none

**Example**

```
:go_to Report!A1
:select_chart
```

The chart gets a frame (mode `CHART`). `Esc` ends it.

### edit_chart

```
edit_chart
```

Opens the settings of the chart at the cursor.

**Key:** `<leader> p e` · **Menu:** Data › Edit chart…

**Arguments:** none

**Example**

```
:go_to Report!A1
:edit_chart
```

The dialog opens for the chart (mode `CHART SETUP`).

### delete_chart

```
delete_chart
```

Deletes the chart at the cursor. The data stays.

**Key:** `<leader> p d` · **Menu:** Data › Delete chart

**Arguments:** none

**Example**

```
:go_to Report!E3
:delete_chart
```

The status line shows `Chart deleted (Ctrl+Z undoes)`.

### copy_chart

```
copy_chart
```

Copies the chart at the cursor for `paste_chart`.

**Key:** `<leader> p c` · **Menu:** Data › Copy chart

**Arguments:** none

**Example**

```
:go_to Report!A1
:copy_chart
```

The status line shows `Chart copied (Ctrl+Space p v pastes it at the cursor)`.

### paste_chart

```
paste_chart
```

Puts the copied chart at the cursor and selects it. On another sheet it shows the same range of that
sheet.

**Key:** `<leader> p v` · **Menu:** Data › Paste chart

**Arguments:** none

**Example**

```
:go_to Report!A1
:copy_chart
:go_to A16
:paste_chart
```

A second chart below the first one, selected (mode `CHART`).

### duplicate_chart

```
duplicate_chart
```

Puts a copy of the chart at the cursor one column to the right and two rows below it, and selects
the copy.

**Key:** `<leader> p u` · **Menu:** Data › Duplicate chart

**Arguments:** none

**Example**

```
:go_to Report!A1
:duplicate_chart
```

The copy starts at `E4` (mode `CHART`).

### export_chart

```
export_chart[!] [file]
```

Writes the chart at the cursor as a PNG image. An existing file is replaced only after pressing
`Enter` once more.

**Key:** `<leader> p p` · **Menu:** Data › Export chart as PNG…

**Arguments**

- `file` (optional): the image file; a name without extension gets `.png`. Without it, the command
  asks and suggests a name
- `!` (optional): with a file name: replace an existing file without asking

**Example**

```
:go_to Report!A1
:export_chart units
```

Writes `units.png`; the status line tells its size in pixels.

## Help, menus and settings

### help

```
help [word]
```

Searches this manual and shows the best match with a list of the others: functions, commands and all
other sections. The word may be incomplete or misspelled, and several words narrow the search. See
[Help](getting-started.md#help).

**Key:** `F1`, `<leader> ?` · **Menu:** File › Help…

**Arguments**

- `word` (optional): what to look for. Without it, the list holds all topics

**Example**

```
:help vlokup
```

The entry of the function `VLOOKUP` (mode `HELP`), although the word is misspelled.

### menu

```
menu
```

Opens the File menu.

**Key:** `<leader> m`, `F10`

**Arguments:** none

**Example**

```
:menu
```

The menu opens (mode `MENU`).

### menu_file, menu_edit, menu_sheet, menu_format, menu_data

```
menu_file
menu_edit
menu_sheet
menu_format
menu_data
```

Open the menu of that name.

- `menu_file`: **Key:** `Alt+F`
- `menu_edit`: **Key:** `Alt+E`
- `menu_sheet`: **Key:** `Alt+S`
- `menu_format`: **Key:** `Alt+O`
- `menu_data`: **Key:** `Alt+D`

**Arguments:** none

**Example**

```
:menu_data
```

The Data menu opens (mode `MENU`).

### context_menu

```
context_menu
```

Opens the menu with the common commands for the selection, at the cursor.

**Key:** `Shift+F10`, `<leader> .`

**Arguments:** none

**Example**

```
:go_to A2:A6
:context_menu
```

The menu opens next to the cell (mode `MENU`).

### settings

```
settings
```

Opens the Settings dialog: theme, number and date formats, mouse, autosave and more. See
[Settings and themes](settings.md).

**Key:** `<leader> o` · **Menu:** File › Settings…

**Arguments:** none

**Example**

```
:settings
```

The dialog opens.

### command

```
command
```

Opens the command line. It is meant for a key binding; typed as a command, it just opens an empty
command line again.

**Key:** `:`, `<leader> :` · **Menu:** File › Command…

**Arguments:** none

**Example**

```
:command
```

An empty command line.
