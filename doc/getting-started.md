# Getting started

## Installing

`calcrs` is written in Rust. In the source folder:

```sh
cargo install --path . --locked   # puts the binary `calcrs` into ~/.cargo/bin
```

`--locked` uses exactly the dependency versions of `Cargo.lock`, the tested ones.

`~/.cargo/bin` must be in your `PATH`. Without installing, `cargo run --release -- [file]`
runs it from the source folder.

## Starting

```sh
calcrs                     # empty workbook
calcrs plan.sheet.yaml     # open a file; if it does not exist, it is created on the first save
```

On the first start a configuration folder `~/.config/calcrs/` is created with a documented
`config.yaml` and the themes (see [Settings and themes](settings.md)). Messages from
loading the configuration appear in the status line.

Colors: on terminals that announce 24 bit color (`COLORTERM=truecolor` or `24bit`) themes
use exact colors, elsewhere the nearest of 256 colors.

## The screen

```
 File  Edit  Sheet  Format  Data                      ← menu line
 B3      │ =SUM(B1:B2)                                 ← address and content of the cell
         A         B         C                         ← column letters
    1 Rent          1200                               ← rows
    2 Food           450
    3 Total         1650
 Budget  Notes                                         ← sheet tabs (active one highlighted)
 NAVIGATE │ budget.sheet.yaml [+] │ F10 menu  Ctrl+S save ...   ← status line
```

- The **edit line** shows the address of the cursor (or the selected range, `A1:B3`) and the
  cell's content as typed: for a formula its source text, not the result.
- The **status line** shows the mode, the file name, `[+]` for unsaved changes, and messages
  or key hints.

## Modes

| Mode | What it is for | How to get there / leave |
|---|---|---|
| NAVIGATE | moving around, selecting, commands | the normal mode |
| EDIT | editing a cell in the edit line | `Enter`, `F2` or just start typing; `Enter`/`Tab` confirm, `Esc` cancels |
| MENU | the drop-down menus | `F10`, `Alt+F/E/S/O/D`; `Esc` closes |
| PROMPT | one-line input in the status line (file name, sheet name, search, ...) | `Enter` accepts, `Esc` cancels |
| FORMAT, RANGES, SORT, CONDITIONAL, RULE, SETTINGS, CHART SETUP | dialogs | `Enter` OK, `Esc` cancel |
| CHART | a selected chart: move and resize it | `<leader> p s`; `Esc` done |

## The leader key

Only well-known shortcuts (`Ctrl+S`, `Ctrl+C`, arrows, ...) are bound directly. Everything
else lives behind the **leader key**, `Ctrl+Space` by default, so nothing collides with your
terminal, tmux or window manager. Press the leader and the status line lists the keys that
can follow, for example:

```
Ctrl+Space … b bold  c …  d …  e export csv  f format dialog  ...
```

`…` marks a group with more keys: `Ctrl+Space d` then shows `a sort ascending  d sort
descending  s sort dialog`. In this documentation `<leader> d s` means: press the leader,
then `d`, then `s`. The leader can be changed in the Settings dialog.

## The menu

`F10` opens the File menu, `Alt+F`, `Alt+E`, `Alt+S`, `Alt+O`, `Alt+D` open File, Edit,
Sheet, Format and Data directly. Left/Right switch menus, Up/Down choose, `Enter` runs the
item, the underlined letter runs an item directly. Each item shows its key binding on the
right, so the menu is also a way to learn the keys.

## Help

`F1` (or `<leader> ?`, File › Help…) searches this manual inside calcrs. From the command
line, `:help word` starts with that word: `:help round`, `:help pivot table`.

- The list shows the matching functions, commands and sections, the best match first, with
  its text next to it. Keep typing to search for something else.
- Misspelled and shortened words are found too: `:help vlokup` finds `VLOOKUP`, `:help srtdsc`
  finds `sort_descending`. With several words, all of them must fit.
- `Up` / `Down` choose an entry, `PageUp` / `PageDown` or the mouse wheel scroll its text.
  `Enter` shows the text in the whole window, `Esc` goes back and closes.

## First steps

1. Type `Rent`, press `Tab`, type `1200`, press `Enter`.
2. Go to the cell below and type `=B1*12`, `Enter`: the result appears, the edit line shows
   the formula.
3. `Ctrl+B` makes the cell bold, `<leader> f` opens the Format dialog for everything else.
4. `Ctrl+S` asks for a file name (`budget` becomes `budget.sheet.yaml`) and saves.
5. `Ctrl+Q` quits. With unsaved changes it warns; pressing `Ctrl+Q` again quits anyway.
