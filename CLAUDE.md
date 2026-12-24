# CLAUDE.md

The purpose of this file is to define for spreadsheet app for a terminal on linux. 

## What is it
The app shall become a spreadsheet calculation, written in rust for a terminal. 

## Capabilities

- The app has a menu on the top for file operations, edit, formating, data manipulation. 
- Menu operations can be activated with a key combo
- A ENTER on a field starts the edit mode. The content can be edited in a line above the table, like
  in common spreadsheets.
- The app offers themes. Some terminals supporting 24 bit color. A theme is stored in a config
directory
- The app supports underlining, italic and bold. 
- Undo and redo are core features (see "Undo / Redo").
- A workbook contains multiple sheets (see "Multiple sheets").

## Layout

The layout should follow the common spreadsheet layout. A menu line, a line for edit cell content
and the table.

From top to bottom:

1. Menu line (File, Edit, Format, Data, ...)
2. Edit line: address of the current cell (e.g. `B7`) followed by its raw content (formula source,
   not the computed value)
3. Table with column headers (`A`, `B`, ... `Z`, `AA`, ...) and row numbers (`1`, `2`, ...)
4. Sheet tab line (one tab per sheet, active sheet highlighted)
5. Status line: current mode, file name, modified marker, short messages/errors

## Decisions

### Project setup

- Cargo binary crate `calcrs` (renamed from `sheet` on 2026-12-09, together with the GitHub
  repository `rako233/calcrs`), Rust edition 2024. The workbook extension stays `.sheet.yaml`.
- Crates: `ratatui` (use its `ratatui::crossterm` re-export, no separate `crossterm` dependency, to
  avoid version mismatches), `serde` + `serde_norway` (YAML), `anyhow` (errors at the app level),
  `dirs` (XDG config directory), `chrono` (calendar math and local time, default features off),
  `plotters` (chart drawing; default features off: `bitmap_backend`, `ab_glyph`,
  `line_series`, `point_series`, so no system font lookup), `png` (chart images),
  `serde_json` (import/export, feature `preserve_order`), `ab_glyph` (own text rasterizing
  in chart images, same version as plotters'), `image`
  (Sixel/iTerm2 chart images through ratatui-image, no default features),
  `ratatui-image` (only its `Picker` for terminal detection: Kitty support, cell size in
  pixels, tmux; default features off plus `crossterm`; pinned exactly, `=13.0.0-rc.1`
  (decided 2026-12-16): `cargo install` ignores `Cargo.lock` without `--locked`, and a
  pre-release requirement also accepts later release candidates, whose API changed (rc.2
  dropped `Picker::capabilities`); move to the final 13.0 when it is out).
  Install instructions use `cargo install --path . --locked`. Added 2026-12-15. `miniz_oxide`
  (0.8, already in the tree: Flate streams of PDFs). Added 2026-12-15. `regex` (1, the
  `REGEX*` functions). Added 2026-12-16.
- **No office spreadsheet files** (decided 2026-12-15): reading and writing `.xlsx`/`.xls`/`.ods`
  (calamine, rust_xlsxwriter, zip, quick-xml) was built and removed again; data is
  exchanged as CSV, YAML or JSON (see "Import and export").
- Formatting: `rustfmt.toml` with 2-space indent and max width 100 (matches the modeline).
- License: MIT (decided 2026-12-16; `LICENSE`, copyright holder `rako233`, `license = "MIT"`
  in `Cargo.toml`, README section "License"). The repository `rako233/calcrs` is public.
  The embedded DejaVu font keeps its own license file in `assets/fonts/`.
- Modules:
  - `address`: `CellAddr` (0-based col/row internally, `A1` text form)
  - `value`: `Value`, `ErrorKind`, coercion, comparison, number formatting
  - `date`: date/time serial numbers, typed date/time/percent literals
  - `formula/`: `lexer`, `parser` (AST), `eval` (`Ctx`, `Lookup` trait), `functions` (table)
  - `workbook`: sheets, cells, dependency graph, recalculation
  - `history`: undo/redo operations
  - `series`: fill series (continuing start values)
  - `file`: YAML load/save
  - `transfer`: import/export of ranges and sheets (CSV, YAML, JSON)
  - `config`: `config.yaml` -> `Settings` (keymap, styles, number separators, undo limit, key
    timeout, warnings)
  - `format`: format attributes, levels, number display with separators
  - `conditional`: conditional format rules (`CondFormat`, `RuleKind`)
  - `dialog`: Format dialog state (fields, choices, custom color input)
  - `clipboard`: OSC 52 and tab-separated text for the system clipboard
  - `keymap`: key parsing (`Chord`), named `Action`s, default bindings, sequence lookup
  - `theme`: theme files -> ratatui styles, truecolor fallback
  - `menu`: menu bar content (titles, items -> actions, accelerators)
  - `chart`: chart model (`Chart`, `ChartKind`), layout guess, data extraction, rendering
    to PNG with plotters (`RenderJob`)
  - `graphics`: Kitty graphics protocol (detection, PNG transmission, placeholders, image
    cache)
  - `filter`: AutoFilter model (`AutoFilter`, `ColumnFilter`, `value_key`)
  - `validation`: data validation rules (`Validation`, `ValidationKind`)
  - `pdf`: printing a sheet range to PDF (own writer, base-14 Helvetica), page setup
  - `numfmt`: number format codes (interned `Code`, rendering, `TEXT`)
  - `pivot`: pivot tables (definition, output cells and formulas)
  - `formula/arrays`: the dynamic-array functions (`SEQUENCE`, `SORT`, `FILTER`, ...)
  - `formula/stats`, `formula/finance`: the fifth function set (statistics with
    distributions; finance)
  - `table`: tables (`Table`, structured reference resolution)
  - `manual`: the built-in help (topics from `doc/`, fuzzy search, text layout)
  - `solver`: goal seek (secant/bisection) and the solver (Nelder–Mead)
- `assets/themes/`: bundled themes `dark.yaml`, `light.yaml` (dark blue text on white, white on gray headers) and
  `tokyo-night.yaml` (Tokyo Night, night variant; decided 2026-12-09), embedded in the binary
  (`config::BUNDLED_THEMES`). At every start the ones missing in the config dir's `themes/`
  are written (best effort; existing files are never overwritten, so edits survive and new
  versions add new themes). A test loads each, so they must stay valid.
- `assets/fonts/DejaVuSans.ttf` (+ license): font of chart images, embedded in the binary
  (matplotlib's default font; no system fonts are used).
- `doc/`: user documentation in Markdown (`doc/README.md` is the index; one file per topic:
  getting started, editing, formulas, functions, formatting, conditional formatting, charts,
  data and files, settings, key reference). Added 2026-12-09. Keep it in sync with the code: a
  change to keys, menus, functions, dialogs or file format updates the matching page.
  The Markdown files are the source of truth (decided 2026-12-24); `doc/calcrs-manual.pdf` is
  generated from them by `python3 doc/make-pdf.py` (needs `pandoc` and `weasyprint`; chapters
  in the order of the contents list in `doc/README.md`, links between files become links in
  the PDF, a missing file or heading is an error). Never edit the PDF; regenerate it when a
  page in `doc/` or the version changes.
  `doc/functions.md` (decided 2026-12-24) has one entry per function (aliases share one): a
  `###` heading with the name(s), the signature(s) as in `SIGNATURES` in a code block, a
  description, `**Arguments**` (a list; `**Arguments:** none`) and `**Example**` with lines
  ``- `=FORMULA` → `result` (note)``. The examples use the tables of the section "Example
  data"; array results are written `{1, 2; 3, 4}` with texts in quotes. The test
  `app::tests::function_reference` checks that every function has an entry, a link in "All
  functions", the signature of the code and every argument described, and calculates all
  examples; `CALCRS_DOC_DUMP=1` prints their results. A new function needs an entry there.
  `doc/commands.md` (decided 2026-12-24) is the same for the command line: one entry per
  navigate action (mirrored ones such as `move_left/right/up/down` share one): a `###` heading
  with the name(s), the signature(s) in a code block (`export[!] [file]`; `[!]` = a `!` skips
  a check), a description, a line `**Key:** ... · **Menu:** ...` (the defaults; a list by name in
  shared entries), `**Arguments**` and `**Example**`: a code block of command lines, then what
  they do. The examples run on `examples/commands.sheet.yaml` (written by hand). The test
  `app::tests::command_reference` compares names, links, keys, menu items and arguments with
  the code, runs every example and checks what its text says as "the status line shows `…`",
  "mode `…`", "cursor (is) on `B7`", "`A1:B2` is selected" or "`B7` shows `…`". A new action, key
  or menu item needs a change there; `doc/keys.md` only links to the page.
- `examples/`: example workbooks (decided 2026-12-16), described in `examples/README.md`.
  `charts.sheet.yaml`: an Overview sheet, then one sheet per chart type (13) with its data
  from A3 (title in A1, note in A2) and the chart at F3 (64x20) showing typical options.
  The test `app::tests::example_files` loads every file there (no error values) and checks
  that the chart example has each chart type once, every chart finds numbers and renders;
  `CALCRS_EXAMPLE_PNGS=<dir>` writes the rendered charts as PNG files. Keep them valid
  when the file format changes.
  `functions-<theme>.sheet.yaml` (decided 2026-12-16): math, statistics, distributions,
  logic, text, conditional, lookup, information, dates, finance, arrays, trigonometry; an
  Overview sheet,
  then one sheet per function (aliases share one; A1 lists the names joined by ` / `), A2
  the argument list from `SIGNATURES`, A3 a description, from row 5 the examples (A the
  formula as text with `'`, B the note, C the live formula, spilling right/down), data from
  column H. The test also checks that every function of the table is named in some A1,
  that A and C hold the same formula, and that a result is an error only when the note
  names that error; `CALCRS_EXAMPLE_DUMP=1` prints every example with its result,
  `CALCRS_EXAMPLE_SCREEN=file:sheet,...` the screen of those sheets (120 x 16). Money
  data and results there are formatted (currency), notes wrap (style `note`). The test
  also renders every function sheet (160 x 40) and fails when a cell shows `###`.
  The files are generated by `examples/generate/functions.py` and `charts.py` (Python 3,
  no dependencies): edit the scripts and regenerate; a new function needs a sheet there.
- `dev-config/`: config dir of debug builds (generated, gitignored).
  - `app`: UI state, modes, input; `ui`: rendering
- Check before committing: `cargo fmt`, `cargo clippy`, `cargo test`.

### TUI library

- `ratatui` for rendering, `crossterm` as backend (keyboard input, colors, 24 bit color support).
- Fall back to the nearest 256/16 color when the terminal does not support truecolor
  (detect via `COLORTERM=truecolor|24bit`).

### Addressing

- Cells are addressed as `<COL><ROW>`: column letters followed by row number, e.g. `A1`, `C12`,
  `AA100`. Columns are base-26 letters (`A`..`Z`, `AA`..`ZZ`, `AAA`...), rows start at 1.
- A sheet has 1,048,576 rows and 16,384 columns (last cell `XFD1048576`; `address::MAX_ROWS`,
  `MAX_COLS`; decided 2026-12-24). Addresses beyond are invalid (`#NAME?` in formulas, a load
  error in files), references shifted or computed beyond are `#REF!`, ranges are cut at the
  edge. The cursor and the table stop there. Pasting, importing, splitting, pivot tables and
  the format painter refuse blocks that do not fit (`CellAddr::has_room`), inserting rows or
  columns (also subtotals) is refused when filled or formatted cells, merged areas or tables
  would leave the sheet (`Workbook::room_to_insert`). The row numbers get wider from row 10000
  on (`ui::row_header_width`).
- Ranges: `A1:C5`.
- Absolute references with `$`: `$A$1`, `A$1`, `$A1` (matters when copying formulas).
- References to other sheets: `Sheet2!A1`, `'My Sheet'!A1:B3` (quotes when the name contains
  spaces or special characters).

### Formulas

A cell content starting with `=` is a formula, everything else is a literal (number, text,
boolean). A leading `'` forces text (`'=abc` is the text `=abc`).

Mechanism:

1. **Parse**: hand-written tokenizer + Pratt (precedence climbing) parser into an AST. No parser
   generator dependency. The formula source text is what is stored and shown in the edit line.
2. **Dependency graph**: when a formula is set, extract all referenced cells/ranges and update a
   graph of "cell X depends on Y" (and the reverse edges for "who must recompute when Y changes").
3. **Recalculation**: on change, recompute only the dirty cell and its transitive dependents in
   topological order.
4. **Cycle detection**: cells in a cycle get the error `#CIRC!`; the app keeps running.
5. **Errors are values**: errors propagate through formulas like values.
   `#DIV/0!`, `#VALUE!` (wrong type), `#REF!` (invalid reference), `#NAME?` (unknown function),
   `#CIRC!` (circular reference), `#PARSE!` (syntax error), `#NUM!` (invalid numeric result:
   `SQRT(-1)`, overflow, NaN), `#N/A` (a lookup found nothing, `NA()`), `#SPILL!` (an
   array result cannot spill), `#CALC!` (empty array, a lambda as result). Wrong argument
   count for a function gives `#VALUE!`.

Implementation details:

- Sheets have a stable numeric `SheetId`; the dependency graph uses `(SheetId, CellAddr)` keys.
  Sheet names in formulas are resolved case-insensitively. Adding/renaming a sheet rebuilds the
  graph and recalculates everything (a dangling `Sheet2!A1` starts working once `Sheet2` exists).
- Single-cell references are kept in a reverse index. Ranges are indexed by the blocks they
  cover (sheet, column, 64 rows), so finding the formulas that read a cell looks only at the
  ranges of its block; ranges covering more than 4096 blocks (whole columns) are kept in a
  list that is scanned (decided 2026-12-09). Measured (release): a sheet of 100k cells with
  four statistical rules draws a frame in ~1 ms; a change plus redraw takes ~35 ms (the
  rules' range statistics are recomputed).
- Recalculation uses Kahn's algorithm (no recursion), so long dependency chains cannot overflow
  the stack. Cells left over after the topological sort (in or downstream of a cycle) get
  `#CIRC!`.
- Coercion: empty is 0 / "" / FALSE depending on context; text that is a number converts to a
  number; other text in arithmetic is `#VALUE!`.
- Comparison like common spreadsheets: numbers < text < booleans, text compared case-insensitively.
- Aggregates (`SUM`, `AVERAGE`, `MIN`, `MAX`, `COUNT`, `AND`, `OR`): values coming from a
  reference or range only count if they are numbers (booleans also for `AND`/`OR`); text and empty
  cells are skipped. Values given directly are converted (`SUM(1, "2")` = 3). Errors propagate
  (except in `COUNT`). `MIN`/`MAX` of nothing is 0, `AVERAGE` of nothing is `#DIV/0!`.
- `IF` evaluates only the chosen branch. `ROUND` rounds half away from zero.
- A formula whose result is a range or array spills (see "Dynamic arrays"): `=A1:A3`
  shows the three values. Where one value is expected (a condition, an argument of a
  scalar function that is not lifted) a multi-cell array is `#VALUE!` (no implicit
  intersection).
- Literal input: numbers are parsed strictly (no `inf`/`NaN`), `TRUE`/`FALSE` case-insensitive
  become booleans, everything else is text.
- Display: numbers right aligned, text left aligned. Numbers are shown with up to 10 decimals
  (trailing zeros removed), exponent form outside 1e-9..1e15. A General number (or a percentage
  without `decimals`) wider than its column loses decimals until it fits, rounded, trailing zeros
  dropped, then scientific notation (never `0` for a non-zero number), like common spreadsheets
  (decided 2026-12-16, `format::fit_number`, screen and PDF); only when nothing fits, and for fixed
  formats (decimals, currency, codes, dates), it shows `###`.

Value types: Number (f64), Text, Boolean, Empty, Error.

Operators (lowest to highest precedence):

| Precedence | Operators                     |
|------------|-------------------------------|
| 1          | `=` `<>` `<` `<=` `>` `>=`    |
| 2          | `&` (text concatenation)      |
| 3          | `+` `-`                       |
| 4          | `*` `/`                       |
| 5          | `^` (power, right associative)|
| 6          | unary `-` `+`                 |
| 7          | postfix `%`                   |

Basic function set (first version), names case-insensitive:

- Information: `ROW`, `COLUMN` (of a reference or the current cell), `ISEVEN`, `ISODD`,
  `ISBLANK`, `ISERROR`, `ISNUMBER`, `ISTEXT`
- Math: `SUM`, `AVERAGE`, `MIN`, `MAX`, `COUNT`, `ABS`, `ROUND`, `INT`, `MOD`, `SQRT`, `POWER`
- Logic: `IF`, `AND`, `OR`, `NOT`
- Text: `CONCAT`, `LEN`, `UPPER`, `LOWER`, `TRIM`, `LEFT`, `RIGHT`, `MID`
- Conditional: `SUMIF`, `COUNTIF`, `AVERAGEIF`, `COUNTA`
- Lookup: `VLOOKUP`, `HLOOKUP`, `XLOOKUP`, `MATCH`, `INDEX`, `IFERROR`, `NA`
- Date and time: `DATE`, `TODAY`, `NOW`, `YEAR`, `MONTH`, `DAY`, `WEEKDAY`, `HOUR`, `MINUTE`,
  `SECOND`

Details of the second function set (2026-12-09):

- Criteria (`*IF`) like common spreadsheets: a value (`5`, `"apple"`), or text with an operator
  (`">=10"`, `"<>x"`); text matches case-insensitively with wildcards `*`, `?` (`~` escapes); `""` /
  `"="` match empty cells. Comparisons only between numbers or between texts. The value range of
  `SUMIF`/`AVERAGEIF` is read from its top-left in the shape of the criteria range.
- Lookups: exact matches use the same equality (wildcards in text); approximate `VLOOKUP` /
  `HLOOKUP` (default, 4th argument `TRUE`) and `MATCH` type 1 (default) find the largest value
  `<=` the needle in an ascending list, `MATCH` type -1 the smallest `>=` in a descending one.
  Not found is `#N/A`, a column/row index outside the table `#REF!`. `XLOOKUP` is exact only,
  with an optional "if not found" value; lookup and return ranges must be one row or column of
  the same length (`#VALUE!` otherwise). `INDEX` with one index works on a single row/column.
- `IFERROR` evaluates the fallback only for an error.
- Range arguments keep their shape (`Ctx::grid`) for these functions.
- **Dates and times are serial numbers** like common spreadsheets: days since 1899-12-30, the time
  of day as fraction. Serial 1 is 1900-01-01 and serial 60 the fictitious 1900-02-29 (shown and
  typed as such; decided 2026-12-09), so all serials match the common spreadsheet numbering;
  `WEEKDAY` counts on serials the same way. Dates before 1900 (which that numbering does not have)
  continue below serial 1 with the real calendar. `DATE` rolls months/days over in serial numbers
  (`DATE(1900,3,0)` is 60) and maps years 0..1899 to 1900+ (the common convention); dates outside
  years 1..9999 are `#NUM!`.
- Typed literals `2026-12-09`, `2026-12-09 14:30[:15]`, `14:30[:15]` and `12.5%` are numbers
  (content stays as typed; text in arithmetic converts the same way). Dates typed in the
  configured `date_format` (`09.12.2026`, also with a time) are stored as ISO, like numbers
  are stored canonically, and the edit line shows them in the configured style again.
  Typed currency (`$1,234.50`, `-$5`, `12 kr` with the configured symbol) is stored as the
  plain number. When typed (or terminal-pasted) into a cell without a number format, the
  cell gets the matching format (`date`, `time`, `datetime`, `percent`, `currency`), and a
  date/time/currency value that does not fit widens its column; same undo step.
- **Formulas inherit a number format** from their inputs when no level sets one (decided
  2026-12-09, like common spreadsheets): references pass their kind on; `date + n` is a date,
  `date - date` a number of days, `date + time` a date and time, `time + time` a time; `x%`
  a percentage; `TODAY`/`DATE` date, `NOW` date and time; finance amounts
  (`formula::MONEY_FUNCTIONS`: `PMT`, `IPMT`, `PPMT`, `PV`, `FV`, `NPV`, `XNPV`, `CUMIPMT`,
  `CUMPRINC`, `SLN`, `SYD`, `DB`, `DDB`, `FVSCHEDULE`) currency, interest rates
  (`RATE_FUNCTIONS`: `RATE`, `IRR`, `XIRR`, `MIRR`, `EFFECT`, `NOMINAL`, `RRI`) percent,
  with 2 decimals when the cell's formula is such a call (added 2026-12-16); `MIN`/`MAX`/`SUM`/`AVERAGE`/`ROUND`
  the kind of their first argument (a range: its top-left cell), `IF`/`IFERROR` that of their
  result branches. Multiplication/division and other functions infer nothing. It is resolved
  at display time as the last level of `effective_format` (cell -> range -> sheet ->
  inferred), so it follows later format changes of the inputs; currency multiplied or divided
  by a plain number stays currency; an explicit `general` stops
  it. Chains are followed 16 levels deep (also ends cycles). Copy/paste carries it like any
  effective format.
- **Volatile functions** (`TODAY`, `NOW`, `formula::VOLATILE`): their cells and dependents are
  recalculated on every change (and on load).

Third function set (decided 2026-12-15; the dynamic-array functions came later, see
"Dynamic arrays"):

- Math: `PRODUCT`, `SUMPRODUCT` (same shapes, else `#VALUE!`), `ROUNDUP`, `ROUNDDOWN`,
  `CEILING`, `FLOOR` (to a multiple, default 1), `SIGN`, `PI`, `EXP`, `LN`, `LOG` (default
  base 10), `LOG10`
- Statistics: `MEDIAN`, `STDEV`/`STDEV.S`, `STDEVP`/`STDEV.P`, `VAR`/`VAR.S`,
  `VARP`/`VAR.P`, `LARGE`, `SMALL` (`#NUM!` for k out of range), `RANK` (descending by
  default, `#N/A` when missing)
- Conditional: `SUMIFS`, `COUNTIFS`, `AVERAGEIFS`, `MAXIFS`, `MINIFS` (all criteria; ranges
  of one shape, else `#VALUE!`; `MAXIFS`/`MINIFS` 0 when nothing matches)
- Logic: `IFS` (`#N/A` when no condition holds), `SWITCH`, `IFNA`
- Text: `TEXT` (number format codes: `0.00`, `#,##0`, `%`, `E+00`, quoted text; date codes
  `y m d h s AM/PM` with month/day names; quoted text does not count when telling date codes
  from number codes), `SUBSTITUTE`, `REPLACE`, `FIND` (case-sensitive), `SEARCH` (wildcards),
  `REPT`, `PROPER`, `VALUE`, `TEXTJOIN`, `EXACT`
- Dates: `EDATE` (day clamped), `EOMONTH`, `DAYS`, `DATEDIF` (`Y M D YM MD YD`),
  `NETWORKDAYS`, `WORKDAY` (Monday..Friday, optional holiday range)
- Finance (the usual sign convention: money paid out is negative): `PMT`, `FV`, `PV`, `NPV`
- Inferred formats: `EDATE`/`EOMONTH`/`WORKDAY` are dates; `ROUNDUP`, `ROUNDDOWN`,
  `MEDIAN`, `LARGE`, `SMALL`, `CEILING`, `FLOOR`, `PRODUCT` and the first argument of
  `SUMIFS`/`AVERAGEIFS`/`MAXIFS`/`MINIFS` pass their kind on.

Fourth function set (decided 2026-12-15):

- References: `OFFSET`, `INDIRECT` (A1 text, a range or a name; `a1` FALSE is `#REF!`),
  `CHOOSE` (only the chosen value is evaluated), `ROWS`, `COLUMNS`. `Ctx::reference`
  resolves references, ranges, names and these three to (sheet, lo, hi), so they work
  wherever ranges are taken (`eval_arg`, `grid`, `ROW`/`COLUMN`); in a value place a
  single cell gives its value, a larger range `#VALUE!`. `OFFSET` and `INDIRECT` are
  volatile (`VOLATILE`), since what they read is not in the dependency graph.
- Statistics: `COUNTBLANK` (empty and `""`), `SUMSQ`, `CORREL`, `SLOPE`, `INTERCEPT`, `RSQ`,
  `FORECAST`/`FORECAST.LINEAR` (pairs where both are numbers; different sizes `#N/A`).
- Dates: `TIME` (wraps after 24 h; inferred kind time), `DATEVALUE` (date), `TIMEVALUE`
  (time), `WEEKNUM` (types 1, 2, 11..17, 21), `ISOWEEKNUM`.
- Text: `CHAR`/`CODE` (Windows-1252), `UNICHAR`/`UNICODE`, `CLEAN`.
- Finance: `RATE` (Newton, `#NUM!` without convergence), `NPER`, `IRR`, `XNPV` (days/365).

Fifth function set (decided 2026-12-16; `formula/stats.rs`, `formula/finance.rs`; checked
against published reference values):

- Statistics: `PERCENTILE`(`.INC`), `PERCENTILE.EXC` (position (n+1)k-1, `#NUM!` outside),
  `QUARTILE`(`.INC`) 0..4, `QUARTILE.EXC` 1..3, `PERCENTRANK`(`.INC`/`.EXC`) (rank
  below/(n-1) resp. (below+1)/(n+1), interpolated between data values, truncated to
  `significance` digits, `#N/A` outside the data), `MODE`/`MODE.SNGL` (first on ties,
  `#N/A` without repeats), `GEOMEAN`, `HARMEAN` (> 0), `AVEDEV`, `DEVSQ`, `SKEW`, `SKEW.P`,
  `KURT`, `COVARIANCE.P`/`COVAR`, `COVARIANCE.S` (pairs like `CORREL`), `STANDARDIZE`,
  `GAMMA`, `GAMMALN`(`.PRECISE`).
- Distributions (`cumulative` TRUE = distribution function, FALSE = density/probability;
  the old names without dots as aliases): `NORM.DIST`, `NORM.S.DIST` (`NORMSDIST` one
  argument), `NORM.INV`, `NORM.S.INV`, `T.DIST`, `T.DIST.2T`, `T.DIST.RT`, `TDIST`, `T.INV`,
  `T.INV.2T`/`TINV`, `T.TEST`/`TTEST` (types 1 paired, 2 pooled, 3 Welch with fractional
  df), `CHISQ.DIST`, `CHISQ.DIST.RT`/`CHIDIST`, `CHISQ.INV`, `CHISQ.INV.RT`/`CHIINV`,
  `BINOM.DIST`, `BINOM.INV`/`CRITBINOM`, `POISSON.DIST`, `EXPON.DIST`,
  `CONFIDENCE.NORM`/`CONFIDENCE`, `CONFIDENCE.T`. Numerics: Lanczos ln Γ, incomplete gamma
  (series / continued fraction) for normal and chi-squared, incomplete beta (continued
  fraction) for t; `NORM.S.INV` by Acklam's approximation plus two Halley steps, the other
  inverses by bracketing and bisection. Degrees of freedom and counts are truncated;
  invalid parameters `#NUM!`.
- Finance: `IPMT`, `PPMT` (numpy-financial's formulas), `CUMIPMT`, `CUMPRINC`
  (the usual argument checks, type required), `SLN`, `SYD`, `DB` (rate rounded to 3
  decimals, first year prorated by `month`, period up to life+1), `DDB` (closed form,
  never below salvage), `XIRR` (Newton, then bisection over a sign change), `MIRR`,
  `EFFECT`, `NOMINAL`, `RRI`, `PDURATION`, `FVSCHEDULE`.

Sixth function set (decided 2026-12-16):

- Lookup: `XLOOKUP` is an array function now (`arrays.rs`): match modes 0 exact *without*
  wildcards, -1 exact or next smaller, 1 exact or next larger, 2 wildcards;
  search modes 1, -1 (last match), 2/-2 (binary; searched linearly, same result on sorted
  data) (`functions::xfind`, `x_modes`); a return array wider than the lookup vector gives
  the matching row (vertical lookup) or column, which spills; an array of lookup values
  gives one (first) result each; omitted `if_not_found` is `#N/A`. `XMATCH` (same modes),
  `LOOKUP` (vector form approximate like `MATCH` 1; array form: first row of a wider than
  tall array, else first column; result from the last row/column).
- Text: `TEXTSPLIT` (column/row delimiters, arrays of delimiters, ignore_empty, match_mode,
  pad_with default `#N/A`; texts), `TEXTBEFORE`/`TEXTAFTER` (instance, negative from the
  end, match_mode, match_end, if_not_found; an empty delimiter matches at the start / end;
  instance 0 or beyond the length `#VALUE!`; element-wise over a text array, array
  functions so a delimiter array is not lifted), `REGEXTEST`, `REGEXEXTRACT` (return mode
  0 first, 1 all in a column, 2 groups in a row), `REGEXREPLACE` (occurrence 0 all, n-th,
  negative from the end; `$1`/`${name}`) with Rust `regex` syntax, `case_sensitivity` 1 =
  ignore case, invalid patterns `#VALUE!`. `REGEXTEST`/`REGEXREPLACE` are lifted.
- `AGGREGATE(function 1..19, options 0..7, refs | array, k)` (`stats.rs`): options skip
  nested `SUBTOTAL`/`AGGREGATE` cells (0..3), hidden rows (odd: by hand, filtered,
  collapsed), errors (2, 3, 6, 7); arrays (not references) are taken whole.
  `Lookup::is_subtotal` also counts `AGGREGATE(` formulas, so `SUBTOTAL` skips them too.

Seventh function set (decided 2026-12-16; `formula/mathfns.rs`): trigonometry and all of
Python's `math` module, checked against Python's values (test `math_functions_match_python`):

- Trigonometry: `SIN`, `COS`, `TAN`, `ASIN`, `ACOS` (`#NUM!` outside -1..1), `ATAN`,
  `ATAN2(x, y)` (spreadsheet order, x first; both 0 `#DIV/0!`), `SEC`, `CSC`, `COT` (0:
  `#DIV/0!`), `ACOT` (0..pi), `DEGREES`, `RADIANS`; hyperbolic `SINH`, `COSH`, `TANH`, `ASINH`,
  `ACOSH` (x >= 1), `ATANH` (|x| < 1), `SECH`, `CSCH`, `COTH`, `ACOTH` (|x| > 1).
- Python's math with spreadsheet names where they exist: `FACT`, `FACTDOUBLE`, `COMBIN`
  (k > n `#NUM!`), `COMBINA`, `PERMUT`, `PERMUTATIONA`, `GCD`, `LCM` (non-negative integers),
  `TRUNC`, `QUOTIENT`, `MROUND` (same signs), `EVEN`, `ODD`, `SQRTPI`, `ERF(lower, [upper])`,
  `ERFC` (`ERF.PRECISE`, `ERFC.PRECISE`; via the incomplete gamma function of `stats.rs`);
  under Python's names: `CBRT`, `EXP2`, `EXPM1`, `LOG1P`, `LOG2`, `ISQRT` (exact), `FMA`,
  `LDEXP`, `HYPOT` (variadic), `DIST(p, q)` (ranges), `FSUM` (Shewchuk's exact partials),
  `FMOD` (sign of x, 0 `#DIV/0!`), `REMAINDER` (IEEE, ties to even), `COPYSIGN`,
  `NEXTAFTER(x, y, [steps])`, `ULP`, `ISCLOSE(a, b, [rel_tol 1e-9], [abs_tol 0])`, `E()`,
  `TAU()`; `MODF`/`FREXP` are array functions (two cells in a row). Python-name aliases of
  existing functions: `FABS`, `POW`, `CEIL`, `PROD`, `SUMPROD`, `LGAMMA`, `COMB`, `PERM(n,
  [k])` (without k: n!), `FACTORIAL`. Left out: `inf`, `nan`, `isinf`, `isnan`, `isfinite`
  (cells never hold infinity/NaN, they are `#NUM!`). Python `log(x)` is `LN`; `LOG` keeps the
  spreadsheet default base 10. The one-number functions are lifted (element-wise).
- Examples: `examples/functions-trigonometry.sheet.yaml` and more sheets in
  `functions-math.sheet.yaml` (aliases share their function's sheet).

Extrapolation (decided 2026-12-16): `TREND`, `GROWTH` (`known_ys, [known_xs], [new_xs],
[const]`; array functions in `arrays.rs`): least squares line y = m·x + b, GROWTH on ln y
(y = b·m^x, y <= 0 `#NUM!`); known x default 1..n, new x default the known x, result in
the shape of new x (spills); `const` FALSE forces b = 0 (GROWTH b = 1); different sizes
`#REF!`, non-numbers `#VALUE!`; one variable only (no multiple regression).

Functions are registered in a table (name -> arity + implementation), so new functions can be
added without touching the parser. Each also has an argument list in `SIGNATURES` (checked
by a test) for the formula help.

#### Formula help

Decided 2026-12-09, like common spreadsheets. While editing a formula (`formula::help`), the status
line shows instead of the key hints:

- the functions whose names start with the word before the cursor (case-insensitive, table
  order, so `SUM` comes before `SUMIF`; not inside strings, after `!`/`$`/`'`, or when a
  `(` follows); the first is bold and `tab` (`commit_right`) replaces the word with it plus
  `(` instead of committing;
- otherwise, inside a function call, its argument list `ROUND(number, [digits])` with the
  argument the cursor is in bold (for repeated arguments `...` the last named one).

### Dynamic arrays

Decided 2026-12-16, like modern spreadsheets.

- **Evaluation**: `Ctx::eval_array` gives a `Grid` (rows x cols of values) for any
  expression; `eval` (scalar context) turns a grid of more than one cell into `#VALUE!`.
  Operators broadcast (`Grid::at_b`: a 1x1 grid, a row or a column is repeated to the
  other's size; mismatched sizes `#N/A` outside). Scalar functions in `functions::LIFT`
  (math, text, logic, information, date parts) are lifted element by element when an
  argument could be an array (`could_be_array`: syntactic); range-taking functions take
  arrays like ranges. Array constants `{1,2;3,4}` (`Expr::Array`; `,` columns, `;` rows,
  equal row lengths).
- **Spilling** (`workbook.rs`): a formula cell whose result is larger than 1x1 writes it
  into the cells right/below (`Sheet.spills`: cell -> (anchor, value);
  `Sheet.spill_areas`: anchor -> (rows, cols, blocked)); both are derived data, not saved,
  cleared by `rebuild`. Blocked (a non-empty cell, another spill, the sheet's edge) gives
  `#SPILL!` in the anchor. `value()` and `Lookup::value` fall back to spills; formulas
  reading a spilled cell depend on its anchor. `evaluate` runs up to 20 passes while spill
  areas change (a spill can unblock/block another). Typing into a spilled cell is allowed
  (the anchor becomes `#SPILL!`); clearing it lets it spill again (`set_cell` recalcs the
  anchors whose areas touched the cell).
- `A1#` (`Expr::SpillRef`) is the anchor's whole spill area (`Lookup::spill_area`); it is
  a range for every range-taking place. On a cell that does not spill it is that cell.
- The edit line on a spilled cell shows the anchor's formula dimmed with
  "(spilled from X)"; spilled cells count as filled (no text spills into them; PDF).
  Their format is inferred from the anchor's formula (`SORT`, `FILTER`, `UNIQUE`, `TAKE`,
  `DROP`, `CHOOSEROWS/COLS`, `TOCOL/TOROW`, `TRANSPOSE`, `VSTACK/HSTACK` pass their first
  argument's kind on).
- Functions (`formula/arrays.rs`): `SEQUENCE`, `TRANSPOSE`, `UNIQUE` (by column, exactly
  once; text without case), `SORT` (index, order, by column; numbers < text < booleans <
  errors < empty), `SORTBY` (several keys), `FILTER` (rows or columns by a matching
  include vector; empty: `if_empty` or `#CALC!`), `VSTACK`/`HSTACK` (padded with `#N/A`),
  `TAKE`/`DROP` (negative from the end), `CHOOSECOLS`/`CHOOSEROWS`, `TOCOL`/`TOROW`
  (ignore 0..3, by column). Omitted arguments (`F(a,,c)`, `Expr::Lit(Empty)`) take the
  default.

### LET and LAMBDA

Decided 2026-12-16, like modern spreadsheets. `LET(name, value, ..., calc)` binds names in a `Scope`
chain (`Ctx.vars`; `Bound::Val(Rc<Grid>)`, `Bound::Ref(sheet, lo, hi)` for references,
so `ROWS(r)` and `SUM(r)` work on a bound range, `Bound::Lambda`). Names shadow named
ranges and tables. `LAMBDA(params..., body)` is a value only where a function is
expected: called directly `LAMBDA(x, x*2)(21)` (`Expr::Invoke`, also after a name:
`f(2)`), bound by `LET`, or given to `MAP`, `REDUCE`, `SCAN`, `BYROW`, `BYCOL`,
`MAKEARRAY` (`Ctx::lambda_helper`). Lambdas capture the visible bindings (lexical scope).
Wrong parameter count `#VALUE!`; a lambda as a cell's result `#CALC!`. `BYROW`/`BYCOL`
lambdas must return single values (`#VALUE!` otherwise).

### Calculation limits

Decided 2026-12-24: no formula may crash the app or run forever.

- The app runs in a thread with a 512 MB stack (`main::STACK`, reserved, not used memory).
  A formula has at most `parser::MAX_NODES` (8192) operators, parentheses and calls
  (`#PARSE!`), which bounds the depth of the tree. Tests with deep formulas need
  `with_app_stack`.
- LAMBDA calls nest up to `eval::MAX_DEPTH` (10000) tree levels (`Lambda.depth` added up;
  about 700 calls of a small recursive function) and one outermost call makes at most 5
  million calls; beyond it `#NUM!` (`ActiveCall`, per thread).
- `IF` with a single condition evaluates only the chosen branch, also inside array
  formulas, so recursion ends; lifted functions evaluate their arguments once.
- Ranges and arrays hold at most `eval::MAX_CELLS` (2^25) cells (`#NUM!`). For functions
  that skip empty cells (`eval_arg`, `SUBTOTAL`, `AGGREGATE`) larger ranges are cut to the
  sheet's used part (`Ctx::used_part`, `Lookup::last_used`). A spill has at most 2^21
  cells (`#SPILL!`).
- Loops over an argument's size stop at infinity (`COMBIN`, `PERMUT`) or are limited
  (`#NUM!`): binomial functions 1e10 trials, `CUMIPMT`/`CUMPRINC`/`DB` 1e6 periods,
  `NETWORKDAYS`/`WORKDAY` 1e6 days and valid dates.
- The test `functions_survive_extreme_arguments` calls every function with extreme values.

### Iterative calculation

Decided 2026-12-16, the common spreadsheet option. `Workbook.calc: CalcSettings { iterative,
max_iterations (100), max_change (0.001) }`. Off: cycles give `#CIRC!` as before. On: the
cells left over by Kahn's sort (cycles and what depends on them) are evaluated in address
order repeatedly (Gauss–Seidel; cells holding `#CIRC!` start empty) until no number
changes by more than `max_change` or `max_iterations` passes ran. Data › Calculation
options… (`<leader> d c`, action `calculation_options`, mode `CALCULATION`,
`CalcDialog`): Iterative on/off, Max iterations (1..=32767), Max change (> 0); one undo
step (`Op::SetCalc`, `set_calc` rebuilds). File: top-level `calculation: { iterative:
true, max_iterations: 100, max_change: 0.001 }`, written only when not the default.

### Links to other workbooks

Decided 2026-12-16. `[file]Sheet!A1` / `'[my file.sheet.yaml]Sheet'!A1:B3` (lexer token
`Bracket`; the sheet name is kept as `"[file]Sheet"`). The file is relative to the
workbook's folder (`Workbook.base_dir`, set on open/save), absolute or `~/`. Linked
workbooks are loaded read-only once (`Workbook.externals`, cached per file name, loaded
and calculated fully; workbooks linking each other in a circle see each other as missing)
and their sheets get ids `EXTERNAL | book << 12 | sheet`. A missing file or sheet gives
`#REF!`. They are not watched: Data › Refresh links (`<leader> d x`, `refresh_links`)
drops the cache and recalculates; saving to another folder refreshes too. Sheet renames
in the linked file are not followed.

### Tables

Decided 2026-12-16, like spreadsheet tables (`table.rs`). `Sheet.tables: Vec<Table>` (`name`,
`lo`, `hi` including the header row and an optional totals row, `totals`, `banded`).
Names follow `table::valid_name` (like names), unique among tables in the workbook.

- Data › Format as table… (`<leader> d b`, `format_table`, mode `TABLE`, `TableDialog`):
  Range (selection or current region), Name (default `TableN`), Totals row, Banded rows;
  on a table cell it edits that table. OK (`App::apply_table`): refuses overlaps and
  duplicate names; switching totals on adds a row below (`Total` in the first column,
  `=SUBTOTAL(109,Name[Col])` under columns with numbers), off clears and drops it; a
  rename rewrites formulas (`formula::rename_table_references`). One undo step
  (`Op::SetTables` plus cells). Data › Convert table to range (`<leader> d n`,
  `convert_to_range`) removes the definition (cells stay).
- Look (`Workbook::table_format`, below every explicit level in `display_format`): header
  bold with a bottom border, totals bold with a top border; banded data rows (every second
  one, `table_band`) get the theme element `table_band` as background when the cell has no
  own background (PDF: light blue-gray).
- Structured references (`Expr::Structured { table, spec }`, `Table::resolve`): `T` (data
  rows), `T[Col]`, `T[#All]`, `T[#Data]`, `T[#Headers]`, `T[#Totals]`, `T[#This Row]`,
  `T[@Col]`/`T[@[Col]]`, `[@Col]` inside the table (table found from the cell),
  `T[[#Totals],[Col]]`, `T[[A]:[B]]`. Column names come from the header cells' displayed
  text, without case. Unknown table `#NAME?`, unknown column or empty part `#REF!`.
  Dependencies: the resolved range (a header cell change rebuilds the graph).
- Typing in the row right below a table without totals row, or in the cell right of its
  header, grows it (`App::grow_table`, part of the cell's undo step). Inserted/deleted
  rows and columns move/resize tables like ranges (dropped when only the header is left).
- File: per sheet `tables: [{ name: Sales, range: A1:C21, totals: true, banded: false }]`
  (`totals` only when true, `banded` only when false); invalid names, ranges under two
  rows, duplicate names are load errors.
- `SUBTOTAL(function, refs...)`: 1..11 (`AVERAGE`, `COUNT`, `COUNTA`, `MAX`, `MIN`,
  `PRODUCT`, `STDEV`, `STDEVP`, `SUM`, `VAR`, `VARP`) leave out rows the AutoFilter hides
  (`Lookup::row_filtered`), 101..111 also rows hidden by hand or in collapsed groups
  (`Lookup::row_hidden`); cells whose formula uses `SUBTOTAL` are skipped
  (`Lookup::is_subtotal`).

### Goal seek and solver

Decided 2026-12-16 (`solver.rs`).

- Goal seek (Data › Goal seek…, `<leader> d g`, `goal_seek`, mode `GOAL SEEK`,
  `GoalSeekDialog`): Set cell (a formula; preset with the cursor cell when it is one), To
  value, By changing (a value cell). `solver::goal_seek`: secant steps from the current
  value, then a bracket search with doubling steps on both sides and bisection; aims at
  |f| < 1e-13·max(1, |goal|), accepts 1e-9. The app sets the cell, reads the result
  (`set_cell` recalculates), restores the old content, then records the found value
  (rounded to 12 significant digits) as one undo step. Not found: message, dialog stays.
- Solver (Data › Solver…, `<leader> d o`, `solver`, mode `SOLVER`, `SolverDialog`, kept
  between uses): Objective (formula cell), To (maximum / minimum / value of + Value),
  Changing (a range of value cells, at most 200), Constraint 1..4 (`range op number|cell`,
  op `<=`, `>=`, `=`; each cell of the range must hold). `solver::minimize`
  (Nelder–Mead with restarts) on the objective (negated for max, squared distance for a
  value) plus `weight · v² · (1 + |base|)` with v the largest relative constraint
  violation, for weights 1e2, 1e5, 1e8, 1e11 (each starting from the last result). The
  result must violate no constraint by more than 1e-6 (relative), otherwise nothing
  changes ("found no values that meet all constraints"). One undo step. Finds a local
  optimum (documented).

### Outline groups

Decided 2026-12-16, like spreadsheet outline grouping. `Sheet.row_groups` / `col_groups`:
`Vec<Group { lo, hi, collapsed }>`; nested or apart, never partly overlapping, at most 7
levels.

- Data menu / leader: `z g` group rows, `z G` group columns (the selection), `z x` / `z X`
  ungroup rows / columns (the innermost group at the cursor), `z -` collapse the innermost
  expanded group at the cursor (rows first, then columns; the cursor moves after it), `z +`
  expand the collapsed group ending right before the cursor's row, else column (the
  outermost such group; inner ones stay collapsed). Actions `group_rows`,
  `group_columns`, `ungroup_rows`, `ungroup_columns`, `collapse_group`, `expand_group`.
  One undo step each (`Op::SetGroups`, rows and columns old/new).
- Collapsed rows/columns are hidden: `Workbook::row_hidden` / `col_hidden` / `col_x`
  include them (so table, cursor, PDF, `SUBTOTAL(10x)` treat them like hidden ones).
- Display: grouped rows show `│` in the first character of the row header, the row
  after a collapsed row group `+` (rows below 1000); the column after a collapsed column
  group shows `+` in its header's first character. A click on such a `+` expands that
  group (`App::expand_before`).
- Groups move with inserted/deleted rows/columns (`shift_groups`, gone when deleted
  completely). File: per sheet `row_groups: ['2:4', '3:3-']` (rows from 1),
  `column_groups: [B:D]`, a trailing `-` marks collapsed; invalid ones are load errors.

### Autocomplete

Decided 2026-12-16, like spreadsheet autocomplete. Setting `autocomplete` (default `true`,
Settings dialog). After each typed character in Edit mode (`App::suggest`), with the
cursor at the end and text that is not a formula, `'`-text or number-like: the text
values of the filled cells right above and below in the column (up to the first empty
cell, at most 10000 each way) that are longer than and start with the typed text
(case-insensitive) are collected; when they all are the same text (without case) it is
`App.suggestion`. The edit line shows its rest dimmed after the typed text. `enter` /
`tab` replace the text with the suggestion (its spelling) and commit; `backspace` drops
the suggestion (first press only), any other editing drops it too.

### Named ranges

Decided 2026-12-15, like workbook-level names in common spreadsheets.

- `Workbook.names: Vec<NamedRange>` (`name`, `sheet` (empty = deleted), `lo`, `hi`);
  `refers_to()` gives `Sheet1!$B$2:$B$13` (`#REF!$B$2...` when deleted). Names are
  case-insensitive and unique; `valid_name`: letter or `_` first, then letters, digits, `_`,
  `.`; not a cell address, not `TRUE`/`FALSE`.
- Formulas: an identifier that is not a function call is `Expr::Name`; `Lookup::name`
  resolves it (`Some(None)` = deleted sheet: `#REF!`, unknown: `#NAME?`). A range name works
  wherever ranges are taken (`eval_arg`, `grid`), a one-cell name as a value, a larger one
  where one value is expected is `#VALUE!`. The dependency graph indexes names as ranges;
  `set_names` rebuilds.
- Data › Define name… (`<leader> y n`, action `define_name`, mode `NAME`): name plus range
  (preset with the selection; `B2:B13` = active sheet, parsed by `chart::parse_data_range`).
  Data › Names… (`<leader> y y`, action `names`, mode `NAMES`): list; `enter` edits, `delete`
  removes, `n`/`insert` new. Each change is one undo step (`Op::SetNames`).
- Go to accepts names. Names follow sheet renames, become `#REF!` when their sheet is
  deleted, move/shrink with inserted/deleted rows and columns (`#REF!` when fully deleted),
  and follow cut/paste of a block containing them (`App::rewrite_names`).
- File: top-level `names: { Costs: Budget!$B$2:$B$13 }`; invalid or duplicate names and
  unknown sheets are load errors.

### Find and replace

Decided 2026-12-15. Edit › Replace… (`<leader> /`, action `replace`, mode `REPLACE`,
dialog keymap): Find, Replace with (text), Match case (default off), Whole cell, Look in
(sheet / selection / workbook), Mode (all at once / one by one). Searched in the raw
content (formula sources), case-insensitively unless matched; the result is stored as raw
content (`set_cell_op`), so a formula stays a formula. All at once: one undo step, "Replaced in N cell(s)"; nothing
found keeps the dialog open. One by one: `enter` jumps to the next match (row by row,
wrapping, sheets in order), the next `enter` replaces it and moves on.

### Hidden rows and columns

Decided 2026-12-15. `Sheet.hidden_rows` / `hidden_cols` (`BTreeSet`). `<leader> z r` /
`z c` hide the selection's rows/columns, `z u` unhides those inside the selection, `z a`
all (Format menu: Hide rows, Hide columns, Unhide, Unhide all); one undo step each
(`Op::SetHidden`). The table leaves them out (width 0, rows skipped; frozen part too),
`col_x` ignores hidden columns, the cursor skips them (`move_cursor`) and leaves hidden
cells after hiding. Formulas still read them. `Workbook::row_hidden` also covers rows the
AutoFilter hides and collapsed groups (see "Outline groups"). They move with inserted/deleted rows/columns. File:
`hidden_rows: [4, 5]` (numbers from 1), `hidden_columns: [D]`.

### AutoFilter

Decided 2026-12-15, like common spreadsheets. `Sheet.filter: Option<AutoFilter>` (range, first row =
header; per column a `ColumnFilter`: allowed values as shown with default number settings
(`value_key`, ISO dates; `None` = all) and/or a condition in `*IF` criteria syntax
(`criterion_matches`); both must hold, all columns must pass).

- Data › AutoFilter on/off (`<leader> a a`, `autofilter`): on for the selection or the
  current region (needs at least two rows), off again. Data › Filter column… (`<leader> a
  f`, `filter_column`, mode `FILTER`): condition line plus checklist of the column's
  distinct values (`filter_values`: numbers < text < booleans, empty last as `(empty)`),
  *(select all)*; `space`/`left`/`right` toggle, `enter` applies ("N of M rows shown").
  Data › Clear filters (`<leader> a x`, `clear_filters`). Each is one undo step
  (`Op::SetFilter`).
- Hiding is evaluated at display time (`row_hidden` -> `row_passes`), so it follows value
  changes. Header cells show `▾` in their last character, `▼` when filtered.
- Moves/grows/shrinks with inserted/deleted rows and columns (column filters follow their
  columns). File: `filter: { range: A1:C20, columns: { A: { values: [x, ''] }, C:
  { condition: '>100' } } }`; a column outside the range is a load error.

### Data validation

Decided 2026-12-15, like common spreadsheets. `Sheet.validation: Vec<Validation>` (range, kind, two
values, `stop`); the first rule containing a cell applies.

- Kinds: `list` (`a, b, c` or `=range`/`=name`; matched case-insensitively, numbers by
  value), `whole`, `decimal`, `date` (minimum/maximum: literals, ISO dates or `=formulas`;
  empty = no bound), `text_length`, `custom` (formula for the range's top-left cell,
  relative references shifted like conditional rules; TRUE or non-zero passes). Empty cells
  always pass. `Validation::check` refuses empty lists/formulas, parse errors, bounds that
  are not numbers, min > max (dialog and loader).
- Checked in `commit_edit` only (not paste, fill, import): `stop` reverts the ops, keeps
  edit mode and shows "Not allowed here: …"; a warning rule keeps the value with
  "Warning: …".
- Data › Validation… (`<leader> d v`, `validation`, mode `VALIDATION`): Range, Allow
  (`none` removes the rule), values, Invalid (refuse / warn); edits the cursor cell's rule
  or adds one for the selection (at the top). One undo step (`Op::SetValidation`).
- Data › Pick from list… (`<leader> d l`, `pick_from_list`, mode `PICK`): the list's values
  in a popup, `enter` stores the chosen one.
- On a validated cell the status line shows "Allowed: …" (a note goes first).
- Rules move with inserted/deleted rows/columns. File: `validation: [{ range, type,
  value, value2, error: warning }]` (`error` default `stop`).

### Notes

Decided 2026-12-15 (cell notes, single line). `Sheet.notes: BTreeMap<CellAddr,
String>`. Edit › Edit note… (`<leader> k e`, `edit_note [text]`, prompt `PromptKind::Note`
prefilled; empty removes), Edit › Delete note (`<leader> k d`); `Op::SetNote`. A red `◥`
in the cell's last character marks a note; on the cursor cell the status line shows
"Note: …". Notes move with inserted/deleted rows/columns; copy/paste/cut/sort leave them.
File: `note:` in the cell (a cell may have only a note).

### Print to PDF

Decided 2026-12-15 (`pdf.rs`). File › Print to PDF… (`<leader> e p`, action `print_pdf`)
opens the Print dialog (mode `PRINT`, `PrintDialog`): Area (text, preset with the
selection or the sheet's area; empty = used area), Paper (A4, Letter, Legal, A3),
Orientation (auto, portrait, landscape), Fit to width, Repeat rows (`1`, `1:2`), Headings,
Gridlines, File (suggested `<stem>-<sheet>.pdf`, `.pdf` added; an existing file needs a
second `Enter`). OK stores the page setup with the sheet (`Sheet.print: PrintSettings`,
`Op::SetPrint`, one undo step when changed) and prints. The command `print_pdf [file]` /
`print_pdf! file` (prompt `PromptKind::PrintPdf`) prints directly: selection, else the
sheet's area, else the used area, with the sheet's settings.

- Range: as above; `pdf::used_range` is A1 to the last cell with content or under a
  chart. Hidden and filtered rows and hidden columns are left out.
- Layout: the paper size (portrait, or landscape when chosen or, with auto, when the
  columns are wider than a portrait page), 36 pt margins, header line (sheet name, bold)
  and footer `Page n of m`; column blocks that fit the width, row chunks of 12 pt rows;
  pages down first, then across. One screen column is 5 pt (a digit at 9 pt).
- Fit to width: the cells are laid out on a page enlarged by 1/scale and drawn through a
  `cm` scaling transform (header and footer unscaled). Repeated rows are put on top of every
  chunk that starts below them. Headings: a gray row of column letters and a column of row
  numbers. Gridlines can be switched off. Borders are 0.6 pt black lines.
- File: per sheet `print: { paper, orientation, fit_width, repeat_rows: '1:2', headings,
  gridlines: false, area }` with only non-default values; it moves with inserted/deleted
  rows/columns (area like a range, repeated rows on row changes).
- Cells: background fills, light gray gridlines, text at 9 pt with the `display_format`
  (conditional formats included) and `display_value`; general alignment like the screen;
  text spills into empty neighbours (clipped there), numbers that do not fit lose decimals
  like on screen (`fit_number`, measured in points) or show `#`s;
  bold/italic choose the Helvetica face, underline/strikethrough are lines, colors via
  `conditional::rgb`, default black. Data bars and icons are not printed.
- Charts anchored in the range: rendered with `chart_job` at 18 x 36 px per cell in the
  default (black on white) colors, placed at their anchor on its page (clipped to the
  printable area).
- Writer: PDF 1.4 by hand; fonts Helvetica, -Bold, -Oblique, -BoldOblique (base-14,
  `/WinAnsiEncoding`, widths from the AFM tables, accented letters as their base letter,
  other characters `?`); content streams and RGB image XObjects Flate-compressed
  (`miniz_oxide`); xref table with byte offsets. Written atomically.


### File format

The workbook file is **YAML**, extension `.sheet.yaml`. Reasons: textual, human readable,
diff-friendly in git, and the same format as config and themes.

Rules that keep it robust and extendable:

- Top-level `format_version` (integer). The loader rejects unknown major versions with a clear
  error and migrates older versions.
- Typed schema via `serde` structs; unknown fields are ignored on load (forward compatibility),
  so new features add optional fields instead of changing existing ones.
- Cells are stored **sparse** (only non-empty cells), keyed by address.
- Cell content is stored as a string, exactly as typed by the user. The writer quotes every value
  that YAML would otherwise read as another type (`'42'`, `'no'`, `'1.10'`); values that are
  unambiguous strings stay bare (`=SUM(A1:A3)`, `Rent`). The loader also accepts unquoted scalars
  in hand-written files (`value: 42` -> `42`, `value: true` -> `TRUE`).
- Cells are written in row-major order (`A1`, `B1`, `A2`, ...) so diffs stay stable; any order
  is accepted on load. Cell addresses are case-insensitive on load.
- The loader rejects with a clear message: missing `format_version`, a newer version, no sheets,
  empty or duplicate (case-insensitive) sheet names, invalid cell addresses, non-scalar values.
- Computed values are not stored; they are recomputed on load.
- Styles are stored as named styles referenced by cells, to avoid repeating attributes.
  On save the names are generated from the attributes (`bold`, `bold_italic`,
  `bold_italic_underline`, ...) and only `true` attributes are written; hand-written files may use
  any name. A cell referencing an undefined style is a load error. A cell may have only a style
  and no `value` (formatted but empty).
- Saving writes to a temp file in the same directory and renames it (atomic save, no corrupt file
  on crash). Symbolic links are followed (the file behind the link is replaced, not the link) and
  an existing file keeps its permissions (decided 2026-12-24; all writes through
  `file::write_bytes_atomic`). The autosave folder is readable by the user only (0700).

Example. The writer emits block style, not the flow style `{ value: ... }` shown here; both are
valid.

```yaml
format_version: 1
styles:
  header: { bold: true, underline: true }
  money:  { decimals: 2, thousands: true }
sheets:
  - name: Budget
    ranges: [{ range: "A1:B1", style: header }]
    column_widths: { A: 20, B: 12 }
    cells:
      A1: { value: "Item", style: header }
      B1: { value: "Cost", style: header }
      A2: { value: "Rent" }
      B2: { value: "1200", style: money }
      B3: { value: "=SUM(B2:B2)", style: money }
  - name: Notes
    cells: {}
```

- `freeze`: first scrolling cell of frozen panes (see "Frozen panes"), e.g. `freeze: B2`.
- `names` and `calculation` (top level), and per sheet `hidden_rows`, `hidden_columns`,
  `filter`, `validation`, `print`, `row_heights`, `pivots`, `merges`, `tables`,
  `row_groups`, `column_groups`, and `note` per cell: see "Named ranges", "Iterative
  calculation", "Hidden rows and columns", "AutoFilter", "Data validation", "Print to
  PDF", "Wrapped text and row heights", "Pivot tables", "Tables", "Outline groups",
  "Notes".
- `charts`: charts of the sheet (see "Charts").
- `column_widths`: column letters -> width in screen columns (including the 1 character gap),
  `2..=200`; only columns that differ from the default (10) are written, in column order.

YAML crate: `serde_norway` (maintained drop-in fork of the unmaintained `serde_yaml`).

Opening and saving:

- `calcrs <file>` opens a file; if it does not exist, an empty workbook is created and saved there
  on the first save.
- `Ctrl+S` saves; without a file name it asks with a "Save as" prompt in the status line.
  `Ctrl+O` asks for a file to open. In prompts `~/` is expanded, and a name without extension
  gets `.sheet.yaml`.
- Save as (also the first save) asks before replacing an existing file other than the workbook's
  own ("File exists, Enter overwrites"; asked again when another existing name is typed there);
  `save_as! file` does not ask (decided 2026-12-24).
- Quitting (`Ctrl+Q`) or opening another file with unsaved changes shows a warning; pressing the
  same key again directly afterwards discards the changes.
- The status line shows the file name and `[+]` when there are unsaved changes.
- Setting `backup_on_save` (default `false`): before saving, the existing file is copied to
  `<file>.bak` (a failure is reported after "Saved …", the save goes on).

### Autosave and recovery

Decided 2026-12-16, like spreadsheet auto-recovery. Setting `autosave_minutes` (default 5, 0 =
off, at most 120; Settings dialog "Autosave (min)").

- `App::tick` runs before every wait for input: after a change (history version differs
  from the last autosave, workbook modified) an autosave is scheduled `autosave_minutes`
  later; the main loop waits at most until then (`App::timeout` is the minimum of the key
  sequence timeout and the autosave; a wake-up for the autosave does not end a pending key
  sequence, `sequence_timed_out`). Due: `autosave_now` writes the workbook (YAML with a
  first line `# calcrs autosave of <path>`) atomically to the recovery file
  `<config dir>/autosave/<stem>-<FNV-1a of the absolute path>.sheet.yaml`, or
  `untitled-<pid>.sheet.yaml` without a file name — never over the workbook. Errors go to
  the status line once per change.
- The recovery file is removed when the document is saved, replaced (new, open, recover)
  or the app quits (also when discarding): it only survives a crash.
- On opening a file (also at startup) and at startup without a file
  (`App::check_recovery`), a recovery file is reported ("Unsaved changes from … were
  autosaved: File › Recover autosave"): for a file, its recovery file when not older than
  the file; without one, the newest `untitled-<pid>` of a process that no longer runs
  (`/proc/<pid>`). File › Recover autosave (`<leader> e r`, `recover_autosave`; refused
  with unsaved changes) loads it as the document with the same path, marked modified
  (`History::mark_unsaved`); a foreign untitled file is deleted after loading.

### CSV export

- File › Export CSV… (`<leader> e c`, command `export_csv [file]`) writes the **data only** of
  the active sheet (decided 2026-12-09): computed values, no formulas, no formats. Rectangle
  from A1 to the last row/column with content (format-only cells do not count; an empty
  sheet gives an empty file).
- Values: numbers in general form with `.` as decimal point and no grouping, independent of
  the configured separators and of `decimals`/`thousands`/percent formats (`12.5%` is
  `0.125`); cells shown as date/time (explicit or inferred format) are ISO text
  (`2026-12-09`, `14:30:00`, `2026-12-09 14:30`); booleans `TRUE`/`FALSE`; errors as text.
- `,` separates fields; fields with `,`, `"`, line ends or leading/trailing spaces are quoted,
  `""` escapes a quote; rows end with `\n`; UTF-8 without BOM. Written atomically.
- The prompt suggests `<workbook stem>-<sheet>.csv` next to the workbook (`<sheet>.csv`
  without a file); `~/` is expanded, `.csv` added when there is no extension. An existing
  file is overwritten only after the prompt asked again ("File exists, Enter overwrites");
  on the command line `export_csv! file` overwrites directly.

### Import and export

Decided 2026-12-15. A dedicated import/export of ranges and sheets as CSV, YAML or JSON
(`transfer.rs`: text <-> grid of `Item`s; the app reads/stores cells). JSON via
`serde_json` (feature `preserve_order`, keys stay in order), YAML via `serde_norway`.

- **Export** (File › Export…, `<leader> e e`, action `export`, dialog mode `EXPORT`):
  Format (csv/yaml/json; changing it changes the file name's extension), Export (the
  selection when there is one, or the whole sheet = A1 to the last filled cell, like CSV
  export), Content (`values`: computed, date/time cells as ISO text, errors as text;
  `formulas`: the raw content, literal numbers as numbers, `TRUE`/`FALSE` as booleans),
  Layout for YAML/JSON (`rows`: list of lists; `records`: the first row gives the keys,
  empty ones `Column N`, repeated ones ` 2`, ` 3`; one object per further row), File
  (suggested `<stem>-<sheet>.<ext>`). Empty cells are `null` (YAML/JSON) or empty fields;
  numbers shortest exact form; CSV like the CSV export (`,`, quoting, `\n`). An existing
  file needs a second `Enter` (message). Written atomically.
- **Import** (File › Import…, `<leader> e i`, action `import`, dialog mode `IMPORT`): File
  (starts in the workbook's folder), Format (`auto` by extension `.csv`/`.yaml`/`.yml`/
  `.json`, or chosen), Into (at the cursor, or a new sheet named after the file stem, made
  unique), Delimiter for CSV (`auto`: the most frequent of `,` `;` tab in the first line
  outside quotes). CSV per RFC 4180 (quotes, `""`, line ends in quotes, `\r\n`/`\n`/`\r`,
  BOM skipped). YAML/JSON: a list of lists, or a list of objects (header row of all keys
  in order of first appearance), or a list of scalars (one column); nested values as JSON
  text; anything else is an error. Every text field is read like typed input
  (`store_typed`: configured separators, dates, %, currency, formulas, `'`), except that
  a plain `.` number always becomes a number; JSON numbers/booleans/null directly. The
  rectangle (widest row) replaces the target (empty fields clear cells), one undo step
  (including the new sheet), the imported area is selected.
- Command line: `export file` / `import file` run directly (format by extension, else an
  error; export: selection or sheet, values, rows; import at the cursor);
  `export! file` overwrites, `export file` refuses an existing file.
- Keys: `<leader> e` is a group: `e e` export, `e i` import, `e c` the quick CSV export.
- Modes: the dialog modes list gains `EXPORT` / `IMPORT` (`Mode::Transfer`).

### Configuration and themes

- Config directory, in order:
  1. `$CALCRS_CONFIG_DIR` if set (any build).
  2. **Debug builds (during development):** `<project>/dev-config/` (path fixed at compile time
     from `CARGO_MANIFEST_DIR`, gitignored), so development never touches the user's config.
  3. **Release builds (for users):** XDG, `$XDG_CONFIG_HOME/calcrs/` (default
     `~/.config/calcrs/`). If it does not exist but the folder of the former name
     (`~/.config/sheet/` with a `config.yaml`) does, that one is copied over at startup
     (message in the status line); the old folder is left in place.
- **A standard config is generated at startup** if `config.yaml` does not exist in that
  directory: `config.yaml` with all settings at their default values, documentation comments and
  the default key bindings listed as comments (generated from the keymap tables, so they always
  match the code), plus the bundled themes. Existing files are not overwritten, with one
  exception: an outdated `config.yaml` that was generated by the app (first line
  `# calcrs configuration.`, or `# sheet configuration.` from the former name) and whose settings all still have their default values is replaced by
  the current template ("updated default config in ..."), so the generated docs and binding list
  stay current. A config with any changed setting, or without the marker line, is never touched. The status line
  reports "created default config in ...". If the directory cannot be written, the app shows the
  error and runs with defaults.
- Main config: `config.yaml` (default theme, undo depth, key mappings, ...).
- Themes: `themes/<name>.yaml`, selected by name in `config.yaml`.
- Built-in default theme compiled into the binary, so the app works without any config files.
- Colors in themes: `"#rrggbb"`, a 256-color index, or a named ANSI color (`red`, `light_blue`,
  `darkgray`, `default`, ...).
- Text attributes: `bold`, `italic`, `underline`, `reverse`.
- Optional `palette:` maps the 16 ANSI color names to `"#rrggbb"`; used for cell format colors on
  24 bit terminals only. Invalid entries make the theme fail to load (reported, default used).
- `"#rrggbb"` is converted to the nearest xterm-256 color (6x6x6 cube or gray ramp) unless
  `COLORTERM` is `truecolor` or `24bit`.
- Theme elements: `menu`, `menu_key`, `menu_active`, `menu_selected`, `menu_disabled`,
  `edit_address`, `edit_content`, `header`, `header_active`,
  `cell`, `cell_cursor`, `cell_selected`, `cell_error`, `tabs`, `tab_active`, `status`,
  `help_code` (code in the help window; default cyan), `table_band` (background of banded table rows; default dark gray), `chart` (chart images: `fg` text/axes, `bg` background, only `#rrggbb` counts; default
  black on white like matplotlib; `Styles.chart_colors`). Elements missing in a theme
  file use the built-in default. `cell_error` and `cell_cursor` are applied on top of `cell`.
- The built-in default theme uses only reverse video, bold, underline and basic ANSI colors
  (red for errors, white on blue for the selection), so it works on any terminal.
- `config.yaml` keys: `theme` (default `default`), `undo_limit` (1000), `key_timeout_ms` (1000),
  `leader` (`ctrl+space`), `number` (`decimal_separator` `.`, `thousands_separator` `,`,
  `currency_symbol` `$`, `currency_position` `before`, `date_format` `yyyy-mm-dd`),
  `system_clipboard` (`true`), `mouse` (`true`), `autocomplete` (`true`),
  `autosave_minutes` (5), `backup_on_save` (`false`), `keymap`.
  All optional.
- Loading config never stops the app: an invalid `config.yaml`, a missing or invalid theme, or bad
  key bindings are reported in the status line at startup, and defaults are used for the broken
  part. Theme names must not contain `/`, `\` or start with `.`.

### Settings dialog

Decided 2026-12-09. File › Settings… (`<leader> o`, action `settings`, mode `SETTINGS`,
dialog keymap) edits the settings of `config.yaml` except the key bindings: theme
(`default` and the files in `themes/`), leader key (text like `ctrl+space`, stored lower
case; refused when it is not a valid key, is a plain character, or is bound on its own in
navigate mode, e.g. `ctrl+s`; `keymap::check_leader`), decimal and thousands separator, currency
symbol (text, shown quoted) and position, date format, undo steps, key timeout (100..10000
ms), system clipboard, mouse, autocomplete, autosave minutes (0..120) and backup on save. `left`/`right`/`space` change a choice, typed characters go into
the text fields (digits only for numbers), `backspace` deletes, `enter` saves, `esc`
cancels. A preview line shows a number, an amount and a date with the chosen settings (or
what is wrong with them).

- Changing the theme previews it at once (the whole screen); `esc` restores the old one.
- `enter` checks the values (`config::check_config`, same rules as loading) and writes them
  with `config::save_settings`: only the lines of these settings change (in place, values
  double-quoted; missing ones are added, a flow-style `number: {...}` becomes block style),
  so comments and key bindings stay. The result must load back to the same
  values, otherwise nothing is written; the write is atomic. A missing `config.yaml` starts
  from the standard one. Then the config is loaded again and applied to the running app
  (styles, numbers, keymap, undo limit, key timeout, clipboard); load problems go to the
  status line.
- Without a config directory the dialog does not open (message).

### Modes and key bindings

No vim-style text editing. There are distinct modes, shown in the status line:

- **Navigate** (default): move the cursor between cells, select ranges, trigger commands.
  `Enter` switches to Edit mode for the current cell. Typing a printable character starts Edit
  mode with that character replacing the content.
- **Edit**: ordinary line editing in the edit line (arrows, Home/End, Ctrl+Left/Right word jump,
  Backspace/Delete). `Enter` commits and moves down, `Tab` commits and moves right (in a
  formula it first completes a function name, see "Formula help"), `Esc` cancels.
- **Menu** (also the context menu, see "Context menu"): entered via `Alt+<letter>` (`Alt+F` File, `Alt+E` Edit, `Alt+S` Sheet, `Alt+O`
  Format, `Alt+D` Data) or `F10` (File). Left/Right switch menus (wrapping), Up/Down move between
  items (skipping separators and disabled items), `Enter` runs the item, a letter runs the item
  with that underlined accelerator, `Esc`/`F10` close. See "Menu".
- **Dialog** (status `FORMAT` / `RANGES` / `SORT` / `CONDITIONAL` / `RULE` / `SETTINGS` /
  `CHART SETUP` / `EXPORT` / `IMPORT` / `NAMES` / `NAME` / `REPLACE` / `FILTER` /
  `VALIDATION` / `PICK` / `PRINT` / `PIVOT` / `DUPLICATES` / `SPLIT` / `CALCULATION` /
  `HELP` / `TABLE` / `GOAL SEEK` / `SOLVER` / `SUBTOTALS`): the Format dialog, the range manager (see "Formatting"), the Sort
  dialog (see "Sorting"), the conditional formats manager and rule dialog (see "Conditional
  formatting"), the Settings dialog, the Chart dialog (see "Charts"), import/export, the
  name manager and name dialog, Find & Replace, the AutoFilter column dialog, the
  validation dialog, the list picker, the Print dialog, the pivot table dialog, remove
  duplicates, text to columns, calculation options, tables, goal seek, the solver and
  subtotals.
- **Chart** (status `CHART`, keymap `chart`): a selected chart is moved and resized (see
  "Charts").
- **Prompt**: one-line input in the status line (file name for Save as / Open, sheet name for
  Rename, Go to target, Find text, command line, CSV export file, chart PNG file, note,
  PDF file of `print_pdf file`). `Enter`
  accepts, `Esc` cancels.

Key bindings are configurable like vim mappings: per mode (`navigate`, `edit`, `menu`, `dialog`,
`chart`; prompts use the `edit` map), in `config.yaml`, mapping a key or a **key sequence** to a named action. User entries
are applied on top of the defaults; mapping a key to `null` or `none` removes a binding.

```yaml
keymap:
  navigate:
    "ctrl+g g": goto_first_cell
    "ctrl+pagedown": next_sheet
    "f5": null
  edit:
    "ctrl+a": cursor_line_start
```

- Key syntax: `ctrl+`, `alt+`, `shift+` plus a character or a key name (`enter`, `esc`, `tab`,
  `backtab`, `backspace`, `delete`, `insert`, `home`, `end`, `pageup`, `pagedown`, `up`, `down`,
  `left`, `right`, `space`, `f1`..`f12`). Case-insensitive; a sequence is keys separated by
  spaces.
- **Leader key** (like vim's `<Leader>`): `leader:` in `config.yaml` (default `ctrl+space`);
  `<leader>` in a binding stands for it (`"<leader> b": toggle_bold`). Purpose: app-specific
  commands live under the leader, so they do not collide with terminal, tmux (user's prefix is
  `Ctrl+A`) or window manager shortcuts. The leader must itself be ctrl/alt or a special key; an
  invalid leader gives a warning and the default is used. Changing the leader moves all
  `<leader>` bindings, defaults included.
- **Which-key help:** while a sequence is pending, the status line shows the typed keys and every
  possible next key with its action (`Ctrl+Space … b bold  i italic  s …`); `…` marks a group
  with more keys.
- **Policy for defaults:** only widely known shortcuts are bound directly (`ctrl+s/o/n/q/z/y/b/u`,
  arrows, F-keys, `alt+<menu letter>`); everything else goes under the leader. No `alt+` defaults
  besides the menus (window managers often take `alt` combos).
- **`:` on its own in navigate mode** opens the command line (decided 2026-12-24): the one plain
  character that can be bound (`keymap::bind`; no sequences starting with it, no other mode);
  `":": null` makes it type text again. An entry starting with `:` needs `enter`/`f2` first.
- **Otherwise a binding must start with ctrl/alt or a special key.** Plain characters always type text (in
  Navigate mode they start editing), so they can neither be bound nor start a sequence. `g g` is
  therefore not allowed; use e.g. `ctrl+g g`.
- Sequences: while the keys typed so far are the start of a longer binding, the app waits (pending
  keys are shown in the status line). If `key_timeout_ms` passes, the keys run their own binding
  if they have one, otherwise they are dropped. An unknown sequence shows "... is not bound".
- Invalid bindings (unknown action, action of the other mode, bad key) are skipped with a warning.
- Status line key hints are generated from the current bindings.

All actions are named, and menus, key bindings and any later command line call the same action
layer. Current actions:

- Navigate: `toggle_bold`, `toggle_italic`, `toggle_underline`, `clear_format`, `format_dialog`, `range_manager`, `widen_column`, `narrow_column`, `fit_column`,
  `insert_rows`, `insert_columns`, `delete_rows`, `delete_columns`, `sort_ascending`,
  `sort_descending`, `sort_dialog`, `copy`, `cut`, `paste`,
  `paste_content`, `paste_format`, `quit`, `new_file`, `save`, `save_as`, `open`, `undo`, `redo`, `new_sheet`,
  `rename_sheet`, `delete_sheet`, `move_sheet_left`, `move_sheet_right`, `freeze_panes`,
  `freeze_top_row`, `freeze_first_column`, `go_to`, `find`, `find_next`, `find_previous`,
  `fill_down`, `fill_right`, `fill_series_down`, `fill_series_right`, `command`, `export_csv`,
  `export`, `import`, `print_pdf`, `settings`, `help`, `conditional_formats`, `replace`,
  `define_name`, `names`, `hide_rows`, `hide_columns`, `unhide`, `unhide_all`,
  `autofilter`, `filter_column`, `clear_filters`, `validation`, `pick_from_list`,
  `edit_note`, `delete_note`, `border_outline`, `border_all`, `border_bottom`, `border_top`,
  `border_left`, `border_right`, `border_none`, `toggle_wrap`, `row_taller`, `row_shorter`,
  `row_auto`, `new_pivot`, `edit_pivot`, `refresh_pivots`, `delete_pivot`, `context_menu`,
  `remove_duplicates`, `text_to_columns`, `merge_cells`, `merge_center`, `unmerge_cells`,
  `format_table`, `convert_to_range`, `goal_seek`, `solver`, `calculation_options`,
  `refresh_links`, `group_rows`, `group_columns`, `ungroup_rows`, `ungroup_columns`,
  `collapse_group`, `expand_group`,
  `new_conditional_rule`, `new_chart`, `select_chart`, `edit_chart`, `delete_chart`,
  `copy_chart`, `paste_chart`, `duplicate_chart`, `export_chart`, `format_painter`,
  `split_panes`, `next_pane`, `prev_pane`, `recover_autosave`, `subtotals`,
  `remove_subtotals`,
  `next_sheet`, `prev_sheet` (both wrap around), `move_left/right/up/down`, `page_up`,
  `page_down`, `select_left/right/up/down`, `clear_selection`, `goto_row_start`,
  `goto_first_cell`, `edit_cell`, `clear_cell` (clears the selection's contents), `menu` (opens
  File), `menu_file`, `menu_edit`, `menu_sheet`, `menu_format`, `menu_data`.
- Menu: `menu_left`, `menu_right`, `menu_up`, `menu_down`, `menu_select`, `menu_close`.
- Chart: `chart_left`, `chart_right`, `chart_up`, `chart_down`, `chart_wider`,
  `chart_narrower`, `chart_taller`, `chart_shorter`, `chart_next`, `chart_previous`,
  `chart_edit`, `chart_delete`, `chart_copy`, `chart_duplicate`, `chart_export`,
  `chart_done`.
- Dialog: `dialog_next`, `dialog_prev`, `dialog_left`, `dialog_right`, `dialog_delete`,
  `dialog_move_up`, `dialog_move_down`, `dialog_new`, `dialog_ok`, `dialog_cancel`,
  `dialog_page_up`, `dialog_page_down` (help window).
- Edit: `commit_down`, `commit_right`, `cancel`, `cursor_left/right`, `cursor_word_left/right`,
  `cursor_line_start/end`, `delete_back`, `delete_forward`.

Default bindings: Navigate: `ctrl+q` quit, `ctrl+n` new file, `ctrl+s` save, `f12` save as, `ctrl+o` open, `ctrl+z` /
`ctrl+y` undo/redo, `shift+f11` new sheet, `ctrl+pageup/pagedown` switch sheet,
`ctrl+shift+pageup/pagedown` move sheet, arrows, `tab` /
`backtab` move right/left, `pageup/pagedown`, `home` row start, `ctrl+home` first cell, `ctrl+g` go to, `ctrl+f` find, `f3` / `shift+f3` find next / previous, `f6` / `shift+f6` next / previous pane,
`ctrl+d` / `ctrl+r` fill down / right,
`shift+arrows` select, `esc` clear selection, `enter`/`f2` edit, `delete` clear, `ctrl+c/x/v` copy/cut/paste, `ctrl+b` bold, `ctrl+u` underline, `f10` and `alt+f/e/s/o/d` menus, `shift+f10` context menu. Menu: arrows, `enter`
select, `esc`/`f10` close. Leader (navigate): `b` bold, `i` italic, `u` underline, `x` clear
format, `f` Format dialog, `r` range manager, `h h` / `h n` conditional formats / new rule, `c l` / `c h` / `c f` column wider / narrower / fit, `+ r` / `+ c` / `- r` / `- c` insert / delete
rows / columns, `d a` / `d d` / `d s` sort ascending / descending / Sort dialog, `n d` / `n r` fill series
down / right, `v v` / `v c` / `v f` paste / content only /
format only, `w` save, `e e` / `e i` / `e c` / `e p` export / import / CSV export / print
to PDF, `/` find and replace, `z r` / `z c` / `z u` / `z a` hide rows / hide columns /
unhide / unhide all, `a a` / `a f` / `a x` AutoFilter / filter column / clear filters,
`d v` / `d l` validation / pick from list, `y n` / `y y` define name / names, `k e` / `k d`
edit / delete note, `t o` / `t a` / `t b` / `t t` / `t l` / `t r` / `t n` border outline /
all / bottom / top / left / right / none, `c w` / `c t` / `c s` / `c a` wrap / row taller /
shorter / automatic, `j n` / `j e` / `j r` / `j d` new / edit / refresh / delete pivot table,
`.` context menu (also `shift+f10`), `d u` / `d t` remove duplicates / text to columns,
`l m` / `l c` / `l u` merge / merge and center / unmerge, `d b` / `d n` format as table /
convert to range, `d g` / `d o` goal seek / solver, `d c` calculation options, `d x`
refresh links, `z g` / `z G` / `z x` / `z X` / `z -` / `z +` group rows / group columns /
ungroup rows / ungroup columns / collapse / expand, `o` settings, `q` quit, `g` first cell, `m` menu, `s n` / `s l` / `s h` new / next / previous
sheet, `s r` rename, `s d` delete, `s H` / `s L` move sheet left / right, `s f` / `s t` / `s c`
freeze panes / top row / first column, `s s` split panes, `v p` format painter, `e r` recover autosave, `d +` / `d -` subtotals /
remove subtotals, `p n` / `p s` / `p e` / `p d` new / select / edit /
delete chart, `p c` / `p v` / `p u` / `p p` copy / paste / duplicate / export chart, `:`
command line. Chart: arrows move, `shift+left/right` narrower/wider, `shift+up/down`
shorter/taller, `tab`/`backtab` next/previous chart, `enter` edit, `delete` delete,
`ctrl+c` copy, `ctrl+d` duplicate, `ctrl+e` export, `esc` done. Edit: `enter` / `tab` commit down/right, `esc` cancel, arrows,
`ctrl+left/right` word jump, `home`/`end`, `backspace`, `delete`. Dialog: `tab`/`down` next,
`backtab`/`up` previous, `left`/`right` change, `delete`/`backspace` inherit (or remove),
`shift+up/down` move, `insert` new, `enter` OK, `esc` cancel.

### Inserting and deleting rows and columns

- `<leader> + r` / `<leader> + c` insert as many rows/columns as the selection spans, before
  it; `<leader> - r` / `<leader> - c` delete the selected rows/columns. Edit menu: Insert rows,
  Insert columns, Delete rows, Delete columns. No confirmation (undoable).
- Everything on the sheet moves: cells, cell formats, range format rectangles (grow when
  inserting inside them, shrink when partly deleted, removed when fully deleted), column
  widths, charts (data range like a range format, anchor like a cell, a deleted anchor goes
  to the deletion point; a chart whose data is deleted completely is removed).
- References are adjusted in all formulas of the workbook that point to the sheet
  (own sheet without prefix, others by name): absolute references move too (they keep pointing
  to the same cells); ranges grow/shrink; a reference to a deleted cell, or a range deleted
  completely, becomes `#REF!`. Implemented with `formula::Shift` (`pos`, `span`, `addr`,
  `rect`) and `adjust_references`.
- Undo: one step with `Op::SetSheetContent` (old/new snapshot of the whole sheet as
  `SheetData`) plus `Op::SetCell` for changed formulas on other sheets. Simple and exact
  (deleted data comes back); memory is proportional to the sheet's content.
- A pending cut is dropped (cell positions changed).

### Sorting

- Data › Sort ascending / Sort descending (`<leader> d a` / `<leader> d d`) sort rows by the
  cursor's column, as one undo step.
- With a selection exactly its rows are sorted (no header detection). Without one, the current
  region around the cursor is used (filled cells connected to it, diagonals included, the
  usual current region), and its first row stays on top as a header if it looks like one: in some
  column of the region the first row is text and the rows below hold only non-text values
  (numbers, booleans, ...), or its key cell is bold and the next row's is not. The status
  line says what was sorted and whether a header was kept.
- Order: numbers < text (case-insensitive) < booleans < errors; descending reverses
  that; empty key cells always go last. Stable (equal keys keep their order).
- Whole rows of the range move with content and cell formats; formulas are shifted like
  copies (`=B5*C5` follows its row). References from outside to the sorted cells are not
  changed (the common behaviour); range formats stay where they are.
- **Sort dialog** (Data › Sort…, `<leader> d s`, mode `SORT`, dialog keymap): the target
  range as above, "Header row" yes/no (preset with the guess), up to three keys (column of
  the range, ascending/descending); the first key is required, later ones may be `none` and
  break ties. Column names show the header text when there is a header. Same keys as the
  Format dialog; `delete` removes a key, `enter` sorts, `esc` cancels.

### Column widths

- Each sheet stores widths per column (`Sheet.col_widths`, default 10 including the gap,
  `2..=200`). The table shows as many whole columns as fit; scrolling keeps the cursor column
  visible.
- Commands on every column of the selection, each one undo step (`Op::SetColWidth`):
  `<leader> c l` wider, `<leader> c h` narrower (by 1), `<leader> c f` fit to the widest
  displayed value (formatted, plus the gap; an empty column goes back to the default). Format
  menu: Column wider, Column narrower, Fit column width.
- Text wider than its column spills into empty neighbour cells (a cell is empty
  when it has no content; a formula returning `""` is not empty): left/general aligned text
  to the right, right aligned to the left, centered to both sides; it stops at the first
  filled cell and leaves the 1 character gap. Spilled characters use the source cell's
  format, except on a highlighted neighbour (cursor, selection), which keeps its highlight.
  Numbers never spill (`###`). Text from cells scrolled out of view spills in too, from
  both sides (`ui::hidden_spill_sources`: the empty cells next to the view up to the first
  filled one, at most 256 columns; not into the frozen part). Layout: `ui::layout_row` on the
  extended row, cropped to the view.

### Command line

- `:` in navigate mode, `<leader> :` or File › Command… opens a prompt (`:`) that runs any navigate action by name
  (the names of the keymap): `freeze_top_row`, `sort-descending`, `UNDO`. `-` counts as `_`,
  case is ignored, a unique prefix is enough; an ambiguous prefix lists the candidates.
- Every command is described in `doc/commands.md`.
- Actions that ask for input take it as argument: `go_to B7`, `find text`, `save_as file`,
  `open file`, `rename_sheet name`, `export_csv file`, `export file`, `import file`; without an
  argument they open their prompt (dialog) as usual.
  Other actions with an argument are an error.
- `quit`, `new_file`, `open` with unsaved changes refuse with a hint; a `!` after the name
  (`quit!`, `open! file`) discards the changes.
- While typing the name, the matching names are shown dimmed after the input; `tab`
  completes to their longest common prefix (plus a space when unique).

### Help

Decided 2026-12-24, like neovim's `:help` (`manual.rs`). `:help word`, `f1`, `<leader> ?` or
File › Help… (action `help`, mode `HELP`, dialog keymap, `App.help_view: HelpView`).

- Content: the pages of `doc/` (without `README.md`) embedded with `include_str!`
  (`manual::PAGES`, in the order of the contents; a test checks that all are there), cut into
  one topic per heading; the entries of `functions.md` / `commands.md` have the kind
  `function` / `command`, others their page's title. So documenting something also adds it to
  the help; there is no separate help text.
- Search (`manual::search`): all words must match; per word, best first: title starts with it,
  a word of the title does, inside the title, misspelled (edit distance 1, from 8 letters 2),
  letters left out (from 5 letters), in the text. The whole query being a name comes first; shorter titles win
  ties. `_` and `-` count as spaces; a leading `=`/`:` and trailing `(` are ignored.
- Window: search line (typing goes on searching), matches (beside the text from 90 columns
  on, else above it) and the text of the selected one. `up`/`down` choose, `pageup`/
  `pagedown` (`dialog_page_up/down`) and the mouse wheel scroll, `enter` shows the text alone
  (there `up`/`down` scroll; `esc` or typing goes back), `esc` closes. Colors: `cell`, the
  chosen match `cell_cursor`, code `help_code`. Links are shown as text only. The keys are on the window's
  lower border.

### Go to, Find, Fill

- **Go to** (`ctrl+g`, Edit › Go to…): prompt for `B7`, a range `A1:C5` (selected, cursor at
  its top-left), or either on another sheet (`Data!B2`, `'My Sheet'!A1:B3`, `$` allowed,
  case-insensitive). Parsed with the formula parser; errors are shown in the status line.
- **Find** (`ctrl+f`, Edit › Find…): prompt (pre-filled with the last search) for text that
  is searched case-insensitively in each cell's content (formula source) and its displayed
  value, **in all sheets** (decided 2026-12-16; spilled values too). Order is row by row,
  then the next sheet in tab order, wrapping; a new search may stop at the cursor cell
  itself. `f3` / `shift+f3` (Find next / previous) repeat it, switching sheets. The status
  line shows `"text": 2 of 5 (Sheet2)` (sheet name only with several sheets) or that
  nothing was found.
- **Fill down / right** (`ctrl+d` / `ctrl+r`, Edit menu): the first row (column) of the
  selection is copied into the rest of it; with one row (column) selected, the row above
  (column left) is the source. Content with formulas shifted like copies, plus the cell
  format. One undo step.
- **Fill series** down / right (`<leader> n d` / `<leader> n r`, Edit › Fill down by series,
  Fill right by series; decided 2026-12-09, like spreadsheet autofill): in each column (row) of
  the selection the filled cells at its start are the start values, the rest of the
  selection continues them (`series::extend`):
  - numbers: linear (least squares fit, a linear trend; one value counts up by 1);
  - typed dates, times, date and times, percentages (all of one kind): linear in serials
    (one value: +1 day, +1 hour, +1 percentage point); dates on the same day of the month
    (or all month ends) a constant number of months apart continue by months (day clamped);
    results are ISO literals;
  - weekday / month names, full or three letters (`Mon`, `January`), cycle, in the case of
    the first value;
  - text with the same prefix and a trailing number (`Item 1`, `Q01`) counts on by the
    step of the start values (leading zeros kept);
  - otherwise (also when a start value is a formula) the start values repeat, formulas
    shifted like copies. Cell formats repeat with the values. One undo step; nothing to
    fill gives a hint.
  The per-line work is `App::fill_cells(seeds, targets)` (seeds and targets in fill
  direction; formulas shifted by the distance from their seed).
- **Fill handle** (decided 2026-12-16, like common spreadsheets): with the mouse on, in
  navigate mode and only while several cells are selected (`has_range`; never on a lone
  cursor cell, decided after use), `▗` in the last character of the selection's (a merged
  area's) bottom-right cell on its last line, style `cell_cursor` (`ui::draw_fill_handle`,
  position in `App.fill_handle`). Pressing it starts `Drag::Fill`; while dragging the
  selection shows the block extended down, up, right or left, whichever way the mouse cell
  is furthest outside (`fill_extent`). On release `fill_handle_drop` fills the new cells
  per column/row with `fill_cells`: the block's cells are the seeds (down/right in order,
  up/left reversed, so series continue backwards); filled cells in the new area are
  overwritten, not seeds. One undo step; the whole area is selected. Released inside the
  block: the selection is restored.

### Split panes

Decided 2026-12-16, like the split window of common spreadsheets. `App.split: Option<Split>`
(`top`/`left`: screen lines/columns of the top/left panes including their headers, `None` = no such
split; `active` pane (row, col); `rows[2]` first rows of top/bottom panes, `cols[2]` first columns
of left/right panes; `cursors` per pane). View state per sheet (`App.splits` by id, swapped in
`switch_sheet`/`enter_sheet`); not saved, no undo.

- `split_panes` (`<leader> s s`, Sheet › Split/unsplit panes) toggles: the split goes
  above and left of the cursor cell (first shown row: only left/right; first shown column:
  only top/bottom; top-left cell: both in the middle, the cursor moves into the bottom-right
  pane); too small a window is refused. Splitting a frozen sheet and freezing a split one
  are refused (message).
- `next_pane` / `prev_pane` (`f6` / `shift+f6`, Sheet menu) cycle top-left, top-right,
  bottom-left, bottom-right; the left pane keeps its cursor (`cursors`), the new one gets
  its own back or its top-left cell. `App::scroll` always holds the active pane's scroll.
- Drawing (`ui::draw_panes`): each pane is a whole table (`draw_table` with its own
  header and row numbers); the active pane first with `follow` (keeps the cursor visible),
  then the others (`follow` false) with the shared rows/columns; page size from the active
  pane; `▪` in the active pane's corner. The layouts are joined (cols by x, rows by y):
  panes side by side share rows and panes above each other share columns, so every pair is
  a cell on screen and mouse hits, borders, notes, filter marks and charts work unchanged
  (`line_in_row` in charts also checks that the lines are adjacent).
- Mouse: a click into another pane (`App.pane_rects`) activates it first.

### Frozen panes

- Per sheet: `Sheet.freeze` is the first cell that scrolls; the rows above and the
  columns left of it always stay on screen (`A1` = nothing frozen). The frozen rows/columns
  are always rows `1..` / columns `A..` (not the rows scrolled to at the moment of freezing).
- Actions (Sheet menu, leader `s` group): `freeze_panes` (`<leader> s f`) freezes at the
  cursor, or unfreezes when something is frozen (at `A1` it only shows a hint);
  `freeze_top_row` (`<leader> s t`), `freeze_first_column` (`<leader> s c`). Each is one undo
  step (`Op::SetFreeze`); the status line says what is frozen.
- Inserting rows/columns above/left of the freeze line moves it (more frozen rows), deleting
  frozen rows/columns shrinks it (`Shift::count`).
- Display: frozen columns first (as many as fit), then the scrolling ones; text does not spill
  across the freeze line. The cursor may move into the frozen part without scrolling; the
  jump in row numbers / column letters marks the line (no separator drawn). Page up/down
  move by the scrolling rows.
- File: `freeze: B2` in the sheet (omitted when nothing is frozen); an invalid cell is a load
  error.

### Mouse

Decided 2026-12-15. Setting `mouse` (default `true`, also in the Settings dialog; switched
on/off at once via the app outbox). Reporting mode: presses/releases (1000) and motion while
a button is held (1002), SGR encoding (1006); not plain motion (1003, which crossterm's
`EnableMouseCapture` would add), so moving the mouse causes no redraws. While on, terminal
text selection and middle-click paste need Shift (terminal behaviour).

- In navigate and chart mode, for the menus, and in edit mode (pointing, below); dialogs
  and prompts ignore the mouse.
- Edit mode (decided 2026-12-16, like common spreadsheets; `App::edit_mouse`): in a formula
  whose character before the edit cursor (spaces skipped) is `=`, `(`, `,`, `;`, an
  operator (`+ - * / ^ & < >`), `:` or `{` (`can_point`), a left click puts the clicked
  cell's reference at the cursor (`point_at`; a merged area as its whole range) and a drag
  (`Drag::Point`) makes it the range from the pressed cell; while the edit text is
  unchanged since (`App.point`: start, length, range, text; `point_valid`) another click
  replaces it. References are relative, on the edited sheet. The pointed range is drawn
  with `cell_selected` (`is_pointed`). Otherwise a click commits the entry (`commit_edit`;
  validation may refuse it) and moves the cursor to the clicked cell.
- Other sheets (decided 2026-12-16): while editing a formula (text starts with `=`), a
  click on a sheet tab (also `‹`/`›`) shows that sheet without ending the edit
  (`view_sheet`: `switch_sheet` keeps the views, the edit text, cursor and `Point` are
  carried over); `App.edit_home` remembers the edited cell's sheet. Pointed references on
  another sheet get its quoted name (`quote_sheet_name`: `Data!B2`, `'My Data'!B2:B9`);
  `Point.sheet` limits the highlight to that sheet. Back on the own tab `edit_home` is
  cleared. `commit_edit` and cancel first return to the home sheet (`return_home`; the
  edited cell comes back from that sheet's saved view), so the formula is stored there.
  Meanwhile the shown sheet's cursor is not highlighted and the edit line's address box
  shows `Sheet!A1` of the edited cell (`edit_home`, `edit_home_cell`). In plain text a tab
  click commits the entry and switches sheets.
- Menus (decided 2026-12-15): a left click on a menu bar title opens that menu (in chart
  mode it ends the chart session), on the open menu's title closes it, beside the titles
  closes an open menu; with a drop-down open a click on an item runs it (separators and
  disabled items do nothing), anywhere else closes it. The UI records the title x ranges
  and the bar's line (`App.menu_titles`) and the drop-down box (`App.menu_box`, like
  `context_box` of the context menu).
- Hit testing uses the table layout of the last frame (`App.table_layout`, set by the UI:
  visible columns with screen x and width, visible rows with screen y) and sheet screen x
  (`Workbook::col_x`, `col_at_x`).
- Navigate: a left click moves the cursor (clears the selection), dragging selects from the
  pressed cell, the wheel moves the cursor 3 rows. A right click opens the context menu
  (see "Context menu"; also from chart mode, which it ends).

### Context menu

Decided 2026-12-15. A pop-up menu (`menu::CONTEXT`, same `Menu`/`MenuItem` model as the
bar) for the selection or the clicked cell, mode `Mode::Context { item, x, y }` (status
`MENU`, menu keymap).

- Opening: right click in navigate or chart mode (inside the selection it stays, outside
  the cursor moves to the clicked cell and the selection is cleared), or the
  action `context_menu` (`shift+f10`, `<leader> .`) at the cursor cell's screen position
  (from `TableLayout`).
- Items, each a navigate action: Cut, Copy, Paste, Paste format only, Format painter |
  Bold, Italic,
  Underline, Wrap text, Merge and center, Unmerge cells | Border outline, Borders all, Border bottom, No borders | Format…,
  Clear formatting, Add conditional rule… | Insert rows, Insert columns, Delete rows,
  Delete columns | Edit note…. Accelerators unique (checked with the bar menus); items
  whose letters are taken have none.
- Keys: `up`/`down` (skipping separators), `enter`, the accelerator letter, `esc`/`f10`,
  `left`/`right` close. Mouse: a left click on an item runs it (on a separator nothing),
  elsewhere closes; a right click closes and opens it again there. Other mouse events are
  ignored while it is open.
- Drawing: `ui::draw_menu_box` (shared with the bar's drop-downs; scroll offset per menu,
  the context menu has key `usize::MAX`) one line below the clicked line, or above it when
  it does not fit above the status line; moved left at the right edge. The UI stores the
  box (`App.context_box`, `MenuBox`) for mouse hit tests. While the mouse is on, the
  terminal's own right-click menu needs Shift.
- Charts: pressing on a chart (topmost) selects it (chart mode, frame); dragging moves it,
  the anchor snaps to the cell under its left edge (`col_at_x`) and keeps the grab offset;
  pressing on its bottom-right cell, or on the frame's bottom-right corner of the selected
  chart, resizes it. A drag that started in navigate mode ends chart mode on release and is
  one undo step (the chart session); in chart mode (keyboard) it stays selected and the
  session continues. A click beside the chart in chart mode ends chart mode and moves the
  cursor there. The view does not follow the chart while dragging.

### Format painter

Decided 2026-12-16, a single-use format painter. `format_painter` (`<leader> v p`, Edit
menu, context menu) keeps the selection's effective formats (cell, range, sheet levels;
`App.painter`, a format-only `Clipboard`, the clipboard itself is untouched) and clears the
selection. While armed (status label `PAINTER` with a hint, `App::painting`), in navigate
mode `edit_cell` (`enter`) applies it to the selection or cursor cell and
`clear_selection` (`esc`) cancels; with the mouse, the release of a click or a selecting
drag applies it. Applying (`apply_painter`): from the target's top-left, the block in its
own size, or repeated over a larger selection; formats stored without inherited attributes
(`set_visible_format_op`, like paste format); one undo step; the area is selected.

### Selection

- A selection is the rectangle between an anchor and the cursor (`App.anchor`, `None` = only the
  cursor cell). `shift+arrows` start or extend it; any plain movement, `esc`, editing a cell,
  switching sheets or opening a file clears it.
- Operations on the selection: clear contents (`delete`, formats are kept), bold / italic /
  underline / clear formatting. Each is one undo step (grouped ops).
- Undo/redo restores the cursor and the selection of the step (`Location.anchor`).
- Display: the address box shows the range (`A1:B3`) instead of the cursor cell; the edit line
  still shows the cursor cell's content. Selected cells use `cell_selected`, the cursor cell
  keeps `cell_cursor`; column and row headers of the whole range use `header_active`.

### Formatting

Concept agreed on 2026-12-09. Status: implemented (model, three levels, rendering, number
separators, theme palette, file format, Format dialog, range manager). Range rectangles move
when rows/columns are inserted or deleted.

**Levels and precedence.** Formatting exists on three levels: **cell**, **range** and **sheet**.
Every attribute is optional ("inherit"), and each attribute is resolved separately: the effective
value comes from the first level that sets it, in the order

    cell  ->  range  ->  sheet  ->  theme (`cell` element) / built-in default

Example: the sheet sets the text color, a range sets bold, a cell inside that range sets only
`decimals: 2` and `bold: false`. That cell gets the sheet's color, is not bold, and shows 2
decimals.

- Sheet format: one per sheet.
- Range formats: an ordered list per sheet of (rectangle, format). Where ranges overlap, the one
  added later wins (per attribute). Ranges are objects of their own: they are listed, edited,
  reordered and removed in the range manager, not implicitly created by selecting.
- Cell format: one per cell, stored separately from content (a formatted cell may be empty;
  clearing content keeps the format), as implemented today.

**Attributes** (`Format`, every field `Option`, `None` = inherit):

| Attribute | Values |
|---|---|
| `fg`, `bg` | color: `default`, one of the 16 ANSI colors (`black`, `red`, `green`, `yellow`, `blue`, `magenta`, `cyan`, `white` and `bright_*`), or custom `#rrggbb` |
| `bold`, `italic`, `underline`, `strikethrough` | `true` / `false` |
| `align` | `general` (text left, numbers and booleans right; the current behaviour), `left`, `center`, `right` |
| `decimals` | digits after the decimal separator, `0`..`15`; unset = general display (up to 10 decimals, trailing zeros removed) |
| `thousands` | digit grouping on/off |
| `number` | `general`, `percent` (value x 100 with `%`, uses `decimals`), `currency` (configured symbol; `decimals` default 2, `thousands` default on; `-$1,234.50`), `scientific` (`1.23E+04`, `decimals` default 2), `date` (`2026-12-09` or the configured `date_format`), `time` (`14:30:00`), `datetime` (date + `14:30`); a date outside years 1..9999 shows `#####` |
| `code` | a number format code (see "Number format codes"); resolved together with `number` |
| `border` | sides `top`, `bottom`, `left`, `right` (bit mask; `none` overrides inherited borders) |
| `wrap` | `true` / `false`: text breaks into lines within the column (see "Wrapped text and row heights") |

- The 16 ANSI colors are drawn with the terminal's own palette, so they follow the terminal's
  color scheme and work everywhere.
- Custom `#rrggbb` is offered in the color chooser only when the terminal supports 24 bit color
  (`COLORTERM`). A file with custom colors still opens anywhere; there they are shown with the
  nearest 256 color (existing fallback).
- `decimals`/`thousands` change only the display. The cell keeps its full value and formulas
  calculate with it. Display rounding is half away from zero. A number that does not
  fit the column shows `###`.
- `number` is the number format kind (decided 2026-12-09): the currency symbol and the date
  style are global settings like the separators (`number.currency_symbol`,
  `currency_position: before|after`, written as is, so `" kr"` after gives `12,00 kr`;
  `date_format`: `yyyy-mm-dd` (default), `dd.mm.yyyy`, `dd/mm/yyyy`, `mm/dd/yyyy`). Times are
  always `HH:MM:SS`. Files and CSV export always use ISO dates.

**Applying formats.**

- Quick commands (`ctrl+b`, `ctrl+u`, `<leader> b/i/u/x`, Format menu items) work on **cell
  level**, on every cell of the selection, as today. A toggle sets an explicit value based on the
  cursor cell's *effective* value, so it can also switch off bold that a cell inherits from a
  range or the sheet.
- **Format dialog** (Format > Format…, `<leader> f`) edits all attributes. "Apply to" chooses the
  level: *Cells* (each selected cell), *Range* (adds a range format for the selection's rectangle),
  *Sheet*. Every field has an "inherit" state. One OK is one undo step.
- **Range manager** (Format > Ranges…): list of the sheet's range formats (rectangle + preview);
  edit (opens the dialog), delete, move up/down (priority).
- Clear formatting removes the cell-level formats of the selection only; range and sheet formats
  are removed in the range manager and the dialog.
- All changes are undoable: `Op::SetFormat` (cell), `Op::SetRangeFormats` (old/new list of a
  sheet), `Op::SetSheetFormat`.

**Format dialog** (modal popup, new mode `dialog` with its own keymap; `Tab`/`Shift+Tab` move
between fields, arrows/space change a field, `Enter` OK, `Esc` cancel; field letters are
accelerators):

    ┌ Format ─────────────────────────────────────────────┐
    │ Apply to:  (•) Cells   ( ) Range A1:C5   ( ) Sheet   │
    │                                                      │
    │ Text color:   [inherit] [default] ■ ■ ■ ■ ■ ■ ■ ■    │
    │                                   ■ ■ ■ ■ ■ ■ ■ ■    │
    │               Custom: [#______]  (24 bit only)       │
    │ Background:   (same as text color)                   │
    │                                                      │
    │ Bold [inherit]  Italic [on]  Underline [off]  Strike │
    │ Alignment:  (•) inherit ( ) general ( ) left ...     │
    │ Decimals:   [inherit]  < 2 >    Thousands [inherit]  │
    │                                                      │
    │ Preview:  1,234.50                                   │
    │                                  [ OK ]  [ Cancel ]  │
    └──────────────────────────────────────────────────────┘

**Rendering order** of a table cell: theme `cell` → effective format (sheet, ranges, cell) →
`cell_error` → selection/cursor highlight. The highlight wins, so the cursor is always visible.
Text is then number-formatted, aligned, and truncated or replaced by `###`.

**File format** (stays `format_version: 1`, all additions optional):

- Styles gain `fg`, `bg`, `strikethrough`, `align`, `decimals`, `thousands`, `number`. Only attributes that
  are set are written; an explicit `false` is written too (`bold: false`), because it overrides
  inherited values. Old files never contain `false` attributes, so their meaning is unchanged.
- A sheet gets `style: <name>` (sheet format) and `ranges:` in priority order:
  `ranges: [{ range: "A1:C10", style: header }]`.
- Generated style names list the set attributes in a fixed order, e.g. `bold`,
  `bold_fg-red_dec2_center`; hand-written files may use any name.

Inserting/deleting rows and columns moves range rectangles like formula references (see
"Inserting and deleting rows and columns").

**Implementation notes:**

- `format.rs`: `Color` (`Default`, `Ansi(0..16)`, `Rgb`), `Align`, `Format` (all `Option`) with
  `or` (per-attribute resolution) and `without_inherited`, `RangeFormat`, `NumberSettings`
  (separators, `format_number`, `canonicalize` for typed input, `localize` for the edit line).
- `Sheet` has `formats` (cell), `ranges`, `format` (sheet). `Workbook::effective_format` and
  `inherited_format` resolve the levels.
- Toggles store a value only where it differs from what the cell inherits (an unset boolean
  counts as `false`), so toggling back leaves the cell without an explicit value.
- Fixed-decimals display and `ROUND` with non-negative digits round on 15 significant decimal
  digits (`format::fixed`), so `2.675` shows `2.68` despite binary floating point.
- Italic is `<leader> i` (no direct default: `Ctrl+I` is the same byte as `Tab` in most
  terminals, and `alt+` combos collide with window managers). `Ctrl+B` is free here: the user's
  tmux prefix is `Ctrl+A`, so default bindings and config examples must not use `Ctrl+A`.
- Format dialog as built (differences to the sketch above): no OK/Cancel buttons, `Enter` is OK
  from any field and `Esc` cancels; one field per line (bold, italic, ... each its own line);
  the selected choice is shown in brackets. Plain keys in the dialog: `space` next value, a
  field's underlined letter focuses it, hex digits type into a custom color. A custom color
  needs all 6 digits, otherwise OK is refused with a message.
- Switching "Apply to" loads the format stored at that level (cursor cell / the range with
  exactly the selection's rectangle, if any / sheet). For *Cells* only the attributes changed
  in the dialog are applied to each selected cell; others keep their own values.
- *Range*: if a range format with the same rectangle exists (last one), it is edited instead of
  adding a duplicate; setting every attribute to inherit removes it.
- Range manager (`<leader> r`): list in priority order with a preview and the generated style
  name; `enter` edits (dialog fixed to that range, returns to the list), `delete` removes,
  `shift+up/down` moves. Every change is one undo step (`Op::SetRanges` holds the old/new list;
  `Op::SetSheetFormat` for the sheet level).
- Generated style names: `bold`, `no-bold` (explicit false), `strike`, `fg-red`, `bg-102030`
  (rgb without `#`), alignment name, `dec2`, `thousands`, number kind (`date`, ...), joined by `_` in that order; an empty
  format is `plain`.

**Decisions** (2026-12-09):

1. **Separators are a global setting** in `config.yaml`:
   `number: { decimal_separator: ".", thousands_separator: "," }`. Decimal separator `.` or `,`;
   thousands separator `,`, `.`, `' '`, `"'"` or `""` (none); both must differ. Invalid values are
   reported at startup and the defaults are used. They apply to number display and to typing
   numbers. Formulas and the file always use `.` as decimal point (and `,` between function
   arguments), so files are the same on every machine:
   - A typed literal number is stored in canonical form (`1.234,5` with `,` as decimal separator
     is stored as `1234.5`). Thousands separators are accepted only in correct groups of three
     (`1,234` ok, `1,5` stays text when `,` is the thousands separator). This is the one exception
     to "content is stored exactly as typed".
   - The edit line shows literal numbers with the configured decimal separator.
2. **The 16 colors** come from the terminal's palette. A theme may optionally define them as
   `palette: { red: "#cc241d", bright_red: "#fb4934", ... }`; on 24 bit terminals those values are
   used for cell formats instead of the terminal palette.
3. **Range formats are created only on purpose** (Format dialog "Apply to: Range"); quick commands
   always work on cell level.
4. **Paste in three variants:** content and format (normal paste), content only, format only.
   See "Copy and paste".

### Wrapped text and row heights

Decided 2026-12-15. `Format.wrap` (a boolean attribute on all levels): text values break
into lines of the column's width minus the gap (`format::wrap_lines`: at spaces, longer
words cut) and do not spill; numbers, booleans and errors never wrap.

- Rows have a height in screen lines (1..=`MAX_ROW_HEIGHT` = 20): `Sheet.row_heights`
  (set by hand, saved, `Op::SetRowHeight`, shifted with rows) wins over
  `Sheet.auto_heights` (derived, not saved: the lines the row's wrapped cells need,
  `Workbook::wrap_heights`/`refit`, skipped when no level wraps, `has_wrap`), else 1
  (`Workbook::row_height`). The app refits the active sheet whenever the history version
  or the sheet changed (`App::refresh_heights`, called before each frame; loading resets
  it), so heights follow typing, formats and column widths without undo entries; PDF
  printing refits first.
- Commands: `<leader> c w` wrap on/off (cell level toggle, `toggle_wrap`), `c t` / `c s`
  the selected rows one line taller / shorter (`row_taller`, `row_shorter`, stored as set
  by hand), `c a` back to automatic (`row_auto`); Format menu: Wrap text, Row taller, Row
  shorter, Auto row height; Format dialog field "Wrap text".
- Table: rows take their lines (frozen rows as many as fit; scrolling, page size and
  keeping the cursor visible count lines); wrapped cells show their further lines below,
  other cells are blank there (text and spill only on the first line). `TableLayout.rows`
  has one entry per screen line (mouse hit test unchanged); borders underline only a row's
  last line (top: above its first), note markers go on the first line. Charts are placed
  by `Workbook::row_y` (the screen line of a row, like `col_x`), so they stay put next to
  tall rows (hidden rows still count, as before).
- PDF: rows are `row_height × 12 pt`, wrapped text is drawn line by line, page chunks
  fill by height.
- File: style key `wrap: true`; per sheet `row_heights: { 4: 3 }` (row number from 1 ->
  lines, 1..=20).

### Subtotals

Decided 2026-12-16, like spreadsheet subtotals. Data › Subtotals… (`<leader> d +`,
action `subtotals`, mode `SUBTOTALS`, `SubtotalDialog`): the list of `sort_target` (first
row = header), At each change in (column, preset with the cursor's), Use function
(`SUBTOTAL_FUNCS`: Sum 9, Count 3, Average 1, Max 4, Min 5, Product 6, Count numbers 2,
StdDev 7, StdDevp 8, Var 10, Varp 11, with the label words Total, Count, Average, ...),
Replace current subtotals (default on), Add subtotal to (check boxes, preset with columns
whose first data cell is a number, else the last column; the grouping column never).

- OK (`App::apply_subtotals`): with replace, old subtotal rows go first
  (`strip_subtotals`); groups are runs of equal displayed values (without case) in the
  grouping column; a row is inserted after each group (from the bottom up) and one for the
  grand total, through `App::apply_shift` (the shifting part of `insert_delete`: the
  sheet's content moves, formulas on other sheets, names, pivot sources and charts follow,
  with ops). Subtotal rows: `<value> <word>` in the grouping column (`'` before text
  starting with `=`), `=SUBTOTAL(code,B2:B3)` in each chosen column, bold; the grand total
  row `Grand <word>` over all rows of the list (nested subtotals are skipped by
  `SUBTOTAL`). Outline groups: all rows above the grand total, and each group's detail
  rows (groups inside the list are replaced). One undo step: one `Op::SetSheetContent`
  (snapshots before and after) plus the ops for other sheets; the list is selected.
- Data › Remove subtotals (`<leader> d -`, `remove_subtotals`): deletes the list's rows
  that hold a `SUBTOTAL(` formula and the outline groups inside it; one undo step; "No
  subtotals here" otherwise.

### Remove duplicates

Decided 2026-12-15. Data › Remove duplicates… (`<leader> d u`, action `remove_duplicates`,
mode `DUPLICATES`, `DedupDialog`): the range of `sort_target` (selection without header,
or the current region with the sort header guess), a header switch and a check box per
column (names from the header row, else `Column X`). OK (`App::remove_duplicates`):
rows whose values in the checked columns equal an earlier row's (text without case,
numbers exactly, empty equal to empty) are dropped; the kept rows move up within the
range with content and cell formats (formulas shifted like sorted ones), the freed rows
at the bottom are cleared; one undo step; "Removed N duplicate row(s); M unique row(s)
remain" / "No duplicate rows found". Ranges with merged cells are refused.

### Text to columns

Decided 2026-12-15. Data › Text to columns… (`<leader> d t`, action `text_to_columns`,
mode `SPLIT`, `SplitDialog`): the cells of one column (the selection, which must be one
column, or the cursor's column of the current region). Fields: Delimiter (`auto` =
`transfer::detect_delimiter` on the first cell, comma, semicolon, tab, space, other with a
typed character), Several as one (drop empty pieces; always for spaces), Destination
(cell, default the column's top). Each cell's displayed value is split with
`transfer::parse_csv` (quotes respected); the dialog previews the first rows. OK writes
the pieces from the destination on with `store_typed` (typed-input rules: numbers,
dates, formats), the area as wide as the most pieces (missing ones clear their cell);
cells with content in that area other than the source cells need a second OK
("This replaces N cell(s)"). One undo step; the result is selected.

### Merged cells

Decided 2026-12-15, like common spreadsheets. `Sheet.merges: Vec<(CellAddr, CellAddr)>` (at least
two cells, never overlapping; `Workbook::merge_at`, `merges_in`; `Op::SetMerges`).

- Commands (Format menu; `<leader> l m` merge, `l c` merge and center, `l u` unmerge;
  actions `merge_cells`, `merge_center`, `unmerge_cells`; the context menu has Merge and
  center and Unmerge cells): merging the selection keeps only the top-left value (others
  cleared, counted in the message), replaces merged areas inside the selection and
  refuses partly overlapping ones; center sets the top-left's alignment (cell level);
  unmerge removes the areas touching the selection. One undo step each.
- Cursor: always on an area's top-left (`App::snap_cursor`: before each navigate key,
  before drawing, after clicks); moving from a merged cell leaves the area in that
  direction (`move_cursor`).
- Table: the cells of a row are built per area: one `RowCell` as wide as the area's
  visible columns of that part (`merged_cell`: the top-left's content, format and
  highlight; blank in its style on the area's further rows). Merged cells neither spill
  nor take spilled text. A merge across the freeze line shows its content in both parts.
- PDF: the area's background is its top-left's, a fill covers the inner gridlines (its
  outline redrawn), the top-left's text is drawn once across the area (clipped to it); no
  spilling in or out.
- Sorting and removing duplicates refuse ranges with merged cells. Inserted/deleted
  rows/columns move and resize areas (`SheetData::shifted`; gone when fully deleted or
  down to one cell). Copy/paste and cut do not carry merges.
- File: per sheet `merges: [A1:D1, F2:F5]`; invalid, one-cell or overlapping areas are
  load errors.

### Pivot tables

Decided 2026-12-15 (`pivot.rs`), like spreadsheet pivot tables but with formulas as output.

- `Sheet.pivots: Vec<Pivot>` on the output sheet: source (`src_sheet` name, "" =
  deleted; range with the field names in its first row), row field, optional column
  field, value fields `(column offset, Agg)` (sum, count, average, min, max; with a
  column field only the first), `anchor` and `out_hi` (the area written last).
- `Pivot::build` writes cells: labels as values (the categories: distinct values, text
  without case, sorted numbers < text < booleans, empty as `(blank)` last; text that would
  read as something else gets `'`), numbers as formulas with literal criteria
  (`SUMIFS`/`AVERAGEIFS`/`MINIFS`/`MAXIFS`, count `COUNTIFS(..., value_range, "<>")`;
  text criteria `"=text"` with `~*?` escaped, numbers as numbers, empty `""`), totals
  with fewer criteria and the grand total as `SUM`/`COUNTA`/`AVERAGE`/`MIN`/`MAX`. Ranges
  are absolute with the sheet name. Layout without column field: field name and `Sum of
  X` headers, a row per category, `Total` row; with one: `Sum of X` and the column
  categories plus `Total` as header, a `Total` column and row. Header row bold with a
  bottom border, total row bold with a top border, row labels bold; values take the
  source's number format by inference (`SUMIFS` passes its first argument's kind).
- Dialog (mode `PIVOT`, `PivotDialog`): Source (text; preset with the selection or current
  region), Rows, Columns (none or a field), Values 1-3 each with a function (2 and 3 only
  without column field), Place at (text, empty = a new sheet `Pivot`, unique). Field names
  come from the source's header row and are refreshed when the source text changes; new
  dialogs guess rows = first non-number column, value = last number column (sum; count
  without numbers).
- OK (`App::apply_pivot`): build (errors: no header/data, no value field, deleted
  source), refuse when the output would overwrite cells that are not the pivot's old
  output, clear the old output (contents and cell formats), write the new one, store the
  definition; one undo step (`Op::SetPivots` plus cells/formats, `AddSheet` for a new
  sheet); the output is selected. Edit (`<leader> j e`, the pivot covering the cursor)
  may move it (place on another sheet clears the old area). Refresh (`<leader> j r`)
  rebuilds all pivots (one step, errors listed); delete (`<leader> j d`) clears the
  output and removes the definition. Actions `new_pivot`, `edit_pivot`,
  `refresh_pivots`, `delete_pivot`; Data menu: Pivot table…, Edit pivot table…, Refresh
  pivot tables, Delete pivot table.
- The source follows renames (`rewrite_pivots`), becomes deleted with its sheet, and moves
  with inserted/deleted rows/columns (`Pivot::shift_source`: field offsets follow their
  columns; a deleted row field removes the definition, deleted value/column fields are
  dropped); pivots on the shifted sheet itself move with it (`SheetData::shifted`, anchor
  and output like cells). A source that grew needs editing; cut/paste does not move
  definitions.
- File: per sheet `pivots: [{ source: Data!A1:C100, rows: A, columns: B, values:
  [{ field: C, function: sum }], anchor: A1, output: A1:D6 }]` (fields as column letters of
  the source sheet; `#REF!A1:C100` for a deleted source).

### Number format codes

Decided 2026-12-15 (`numfmt.rs`), the common custom number format codes.

- `Format.code: Option<Code>`: the code text interned in a process-wide table (`Code` is a
  `u32`, so `Format` stays `Copy`/`Hash`). `code` and `number` resolve as one attribute
  (`Format::or`: the level that sets either wins); a code replaces `number`, `decimals`
  and `thousands` when shown (`display_value` asks `numfmt::render` first).
- Sections `positive;negative;zero;text` (split outside quotes/brackets); the negative
  section shows the absolute value; conditions `[>=100]` choose among the first two
  sections, else the first without a condition. Colors `[Black]`…`[White]` (the 8 ANSI
  colors) set `fg` in `display_format` (below conditional formats, above the cell's
  color). Text values use the 4th section or one containing `@`, otherwise display as
  usual; booleans, errors and empty cells are never affected.
- Number sections: placeholders `0 # ?`, `.` and grouping `,` shown with the configured
  separators, scaling commas after the last digit, `%`, `E+00`/`E-00` (with `#` integer
  placeholders engineering notation), literal text in quotes, `\x`, `_x` (a space), `*x`
  (dropped), `[$€-407]` (the symbol), digits placed into literals between integer
  placeholders (`000-000`). `General` in a section is the general display.
- Date sections (codes `y d h s`, or `m` without digit placeholders): `yyyy yy m mm mmm
  mmmm d dd ddd dddd h hh mm ss AM/PM`; `m` after `h` or before `s` is minutes; `[h]` is
  shown like `h`.
- `numfmt::check` refuses open quotes/brackets, unknown `[...]`, more than four sections
  (Format dialog and loader). `TEXT()` uses the same engine with `.` and `,`.
- Format dialog: field "Format code" (text; typed characters go into it, `Delete`
  removes the last one, empty = inherit). File: style key `format: '...'`; generated style
  names `fmt-<letters and digits>-<hash>`.

### Borders

Decided 2026-12-15. `Format.border: Option<u8>` (bits `border::TOP`, `BOTTOM`, `LEFT`,
`RIGHT`; `Some(0)` = none, overriding inherited borders), a normal attribute on all levels
and in conditional rules.

- Quick commands (cell level, one undo step, `App::borders`): `<leader> t o` outline,
  `t a` all, `t b` / `t t` / `t l` / `t r` the bottom/top/left/right edge of the
  selection, `t n` none (actions `border_outline`, `border_all`, `border_bottom`,
  `border_top`, `border_left`, `border_right`, `border_none`); sides are added to what the
  cell shows; values equal to the inherited ones are not stored. Format menu: Border
  outline, Borders all, Border bottom, No borders. Format dialog field "Border" (inherit,
  none, all, single sides, top+bottom, left+right).
- Terminal (`ui::draw_borders`, after the table, before filter/note marks): right border =
  `▕` in the cell's gap character, left = in the previous column's gap (the row header for
  the first one; `▕` lies on the edge where the underlines begin and end, so corners close,
  unlike `│` in the middle; decided 2026-12-24; the height of the underline is up to the
  terminal, `doc/formatting.md` has the Ghostty setting that closes the bottom corners), bottom = underline of the cell's characters, top = underline of the row
  above on screen. Skipped when no level of the sheet sets a border
  (`Workbook::has_borders`).
- PDF: 0.6 pt black lines on the cell edges. File: style
  key `border: all | none | top+bottom | ...`; style names `border-top-bottom`.

### Conditional formatting

Decided and implemented 2026-12-09, modelled on the usual rules manager and "New Formatting
Rule" dialog of spreadsheets.

- Per sheet an ordered list of rules (`Sheet.conditional`, `conditional::CondFormat`):
  range, rule kind, up to two values, format. When a rule holds for a cell of its range, the
  cell is shown with the rule's format.
- **Precedence:** rules are on top of all other levels: `conditional -> cell -> range ->
  sheet -> inferred`, per attribute. Among rules the **first** in the list wins (like
  the usual rules manager; new rules are added at the top). `Workbook::display_format` resolves it
  and is used only for showing cells (table, column fit, Find, system clipboard text, CSV
  dates); `effective_format` (copy/paste, toggles, sort header guess) does not include
  rules, so pasting never bakes a rule's result into cell formats.
- **Rule kinds** (file names): cell value `greater_than`, `less_than`, `greater_or_equal`,
  `less_or_equal`, `equal`, `not_equal`, `between`, `not_between` (either order of the two
  values); text `text_contains`, `text_not_contains`, `begins_with`, `ends_with`
  (case-insensitive, on the displayed general value, so numbers work too); `blank`,
  `not_blank`, `error`, `no_error`; banding `odd_rows`, `even_rows`, `odd_columns`,
  `even_columns` (counted from the range's first row/column: its first row is odd);
  `formula` (true when the result is TRUE or a non-zero number); statistics over the range
  (decided 2026-12-09): `top_n`, `bottom_n` (value: count; ties included), `top_percent`,
  `bottom_percent` (value: 1..100 % of the numbers, at least one), `above_average`,
  `below_average` (strictly), `duplicate`, `unique` (non-empty, non-error values, text
  case-insensitive); visual rules without a format: `color_scale` (value: 2 or 3 colors
  low..high, names or `#rrggbb`, e.g. `red yellow green`; the background blends by the
  value's place between the range's smallest and largest number), `data_bar` (value: a
  color; the cell's background is filled from the left in proportion to the value between
  min(0, smallest) and max(0, largest); not drawn under cursor/selection), `icon_set`
  (value: `arrows` ↑→↓, `triangles` ▲▬▼, `circles` ●; green/yellow/red for the top,
  middle, bottom third of the range's number span, shown before the value). Statistical
  and visual rules only consider numbers (duplicates: all values).
- An empty cell counts as 0 in value rules (as `""` against a text value) and as
  empty text in text rules (`text_not_contains` matches it); errors never match value or text
  rules (use `error`).
- **Values** are literals (`.` as decimal point, like formulas) or `=formulas`. Formulas
  (also the `formula` rule, `=` optional there) are written for the **top-left cell** of the
  range: relative references move with the cell, `$` parts stay (`=$C2>100`, `=$F$1`).
  Implemented with `Ctx.offset`; `Ctx.cell` gives `ROW()`/`COLUMN()`. A formula that fails to
  parse is refused in the dialog; an error result never matches.
- Rules are evaluated at display time (no dependency graph), so they always reflect the
  current values. Statistics of a rule's range (sorted numbers, value counts) are cached in
  the workbook per (sheet, range) and dropped on every value change (`range_stats`).
  Color scales are part of `display_format` (background); bars and icons come from
  `Workbook::decor` and are drawn by the table only.
- **Rules manager** (Format › Conditional formats…, `<leader> h h`, mode `CONDITIONAL`):
  list in priority order with preview and description; `n`/`insert` new rule for the
  selection, `enter` edit, `delete` remove, `shift+up/down` priority, `esc` close.
- **Rule dialog** (Format › Add conditional rule…, `<leader> h n`, mode `RULE`): Range (text,
  preset with the selection), Rule (`left`/`right`/`space` cycle the kinds), Value / From +
  To as needed; typed characters go into the focused text field, `backspace` deletes.
  Choosing a kind fills in its default value (`10`, `red yellow green`, `blue`, `arrows`)
  when the value field is empty or still holds the previous kind's default.
  `enter` checks the rule (values of statistical/visual rules too) and opens the **Format
  dialog** for its format ("Apply to" shows the rule and is fixed; visual rules are stored
  right away); `enter` there stores the rule (an empty format is refused), `esc`
  returns to the rule dialog. Each change is one undo step (`Op::SetConditional`, old/new
  list).
- Inserting/deleting rows/columns moves and resizes rule ranges like range formats and
  adjusts their formulas; renaming/deleting sheets and moving cut blocks rewrite rule
  formulas like cell formulas (`rewrite_formulas`); a cut block takes the parts of rules
  inside it along (see "Copy and paste"); sorting does not change rules.
- File: per sheet `conditional:` in priority order:
  `- { range: A2:D20, rule: even_rows, style: band }`,
  `- { range: B2:B20, rule: between, value: '1', value2: =$F$1, style: bold }`; `style` is
  omitted for rules without a format. Unknown rules, bad ranges, unknown styles and invalid
  values (count, percent, colors, icon set) are load errors.

### Charts

Decided and implemented 2026-12-15. Charts float over a sheet like in common spreadsheets, drawn as
images with the Kitty graphics protocol in a matplotlib-like style.

- **Model** (`chart::Chart`, `Sheet.charts`, drawn in list order, later on top): type
  (`line`, `column` = vertical bars, `bar` = horizontal bars, `area`, `scatter`, `bubble`,
  `histogram`, `box`, `waterfall`, `pie`, `doughnut`, `radar`, `combo`; all but the first
  four added 2026-12-15), data range,
  `by_rows` (series in rows), `header` (series names in the first row / column), `labels`
  (category labels in the first column / row; x values for scatter), title, legend on/off,
  axis titles (`x_title`/`y_title`: the horizontal/vertical axis as on screen), `stacking`
  (`none`/`stacked`/`percent`, column/bar/area only), `markers` (line only), manual axis
  bounds (`chart::Scale`, see below),
  anchor cell (top-left) and size in **screen columns x rows** (default 60x18; 10..290 x
  4..290; the upper limit comes from the placeholder diacritics). Moving keeps the size in
  screen cells, so changing column widths does not stretch a chart.
- **Layout guess** (new chart, and when the dialog's data range changes): series run along
  the longer side (`by_rows` when wider than tall); labels when the first column holds text
  (numbers shown as date/time count as text) below its first cell; header when the first row
  holds text; an empty top-left corner with a header means labels too.
- **Data**: numbers only; other cells are gaps (lines break there). Category labels use the
  displayed cell text. Without labels the categories are 1, 2, ...; series without header
  are `Series 1`, ... The data may be on another sheet (see "Remaining options").
- **Rendering** (`RenderJob`): plotters into an RGB buffer, PNG encoded. Pixel size = chart
  cells x terminal cell size (from the picker); text is about 3/4 of the cell height. Style
  like matplotlib: `tab10` series colors, all four spines, no grid, outward ticks, 5%
  margins (bars start at 0), tick labels without trailing zeros, title on top, legend in the
  corner with the fewest data points (matplotlib's `best`, approximated). Font: embedded
  DejaVu Sans. Empty data shows "No numbers to chart".
- **Types and options** (decided 2026-12-15, after the list of missing charts):
  - Stacking (`chart::segments`, (base, top) per series and category): bars stack positive
    values upwards and negative ones downwards from 0 (gaps stay gaps); areas add up like
    matplotlib's `stackplot` (gaps count as 0); `percent` first divides by the category's
    total of absolute values, the value axis is labelled with `%` and has no margins.
    Stacked bars use the full 0.8 category width, side by side ones share it.
  - Area: filled polygon per contiguous run (unstacked areas are see-through, alpha 0.4,
    stacked 0.85), top edge stroked; the category axis runs from the first to the last
    category without margins.
  - Markers: discs of ~3.2 x the line width at each point (`stroke` with a single point);
    scatter points are such discs too; the legend shows them on the line sample.
  - Axis titles: plotters' `x_desc`/`y_desc` with extra label room.
  - Pie (`draw_pie`): the first series' positive values, from 12 o'clock clockwise (the
    common convention), rasterized with 4 x 4 supersampling (`fill_pie`); names outside, percentages
    inside for slices >= 4% (black or white by slice brightness; integer >= 10%, one
    decimal below); no legend, axes or bounds. Colors cycle `tab10`; the last slice never
    gets the first slice's color. Title drawn above it.
  - The dialog shows only the fields of the type (`ChartDialog::shows`); values of hidden
    fields are dropped on OK. For pies a hint says that only the first series is used.
- **Data labels, log scale, scatter lines, histogram** (decided 2026-12-15):
  - `data_labels`: values (sig. 4 digits) above columns / right of bars (below / left for
    negative), centered inside stacked segments (black or white by color, only when the
    segment is at least the text size; 100% stacking shows the share), above line, area
    and scatter points, counts above histogram bins; only inside the plot; drawn before
    the legend. With labels the value range gets 8% room at the top (and at the bottom with
    negative values) unless the bound is set, not for stacked charts.
  - `log_scale` (all but pie; hidden with 100% stacking), `x_log` (scatter): data is drawn
    in log10 space on a linear plotters axis; values <= 0 are left out; stacked segments
    are computed on real values, then transformed; a base a log axis cannot show (0) is
    the axis bottom. Ticks: powers of ten (`log_tick`: `1`, `100`, `0.01`, `1e7`), other
    ticks only for spans under two decades. Bounds must be > 0 (`Scale::check_with`, also
    on load). Trendlines are fitted to real values and sampled in the transformed space.
    Combo: both value axes.
  - `lines` (scatter): polyline through the points in data order, gaps split it; legend
    sample line with dot.
  - `histogram`: `chart::histogram` counts each series' values in shared bins: width
    `Scale.bin_width` or Scott's rule (3.5 sd / n^(1/3), sample sd) rounded up
    by `nice` (1, 2, 2.5, 5 x 10^k); bins start at a multiple of the width, a value on an
    edge goes to the higher bin, at most 500 bins (wider then). Drawn as adjacent bars on
    a numeric x axis (bin edges, no margins) with a 1 px background-colored outline;
    several series overlap see-through (alpha 0.6). Categories are not used.
  - Dialog: Data labels (not pie), Lines and Log scale (x) (scatter), Log scale, Bin width
    (histogram, number text, empty = auto). The dialog is 76 columns wide.
- **Bubble, box, waterfall, doughnut, radar** (decided 2026-12-15, the common chart types):
  - Bubble: series come in pairs (values, sizes); `draw` reshapes the data to the value
    series and keeps the sizes; area proportional to size (largest = 15% of the plot's
    smaller side as diameter), alpha 0.6 (`Stroke.alpha`); no size series: equal bubbles;
    sizes <= 0 skipped. Numeric x like scatter (10% margins, 6% on the value axis), x log
    and bounds; no trendline/lines. Number formats by original series index (`orig`).
  - Box (`box` in files): one box per series, series names as categories; `box_stats`:
    quartiles by linear interpolation (numpy/matplotlib), whiskers at the most extreme
    values within 1.5 IQR, outliers as dots; box filled (series color at 35%) with outline,
    thick median line, caps; data label = median right of the box; no legend.
  - Waterfall: first series; `waterfall()` turns values into floating bars on the running
    total; categories whose name contains "total" (case-insensitive) show the running total
    from 0 (own value ignored); empty cells give no bar. Colors increase tab10 blue,
    decrease orange, total gray; legend Increase/Decrease/Total (only those present); thin
    connectors at the running total; data labels = change (total: the sum); no log scale.
  - Doughnut: `draw_pie` with rings (`PieSpec.rings`): hole 50% of the radius, one ring per
    series (first inside); colors by category (`slice_color`) so a category matches across
    rings; names outside the outer ring; percentages where the segment is big enough.
  - Radar (`draw_radar`): spokes from 12 o'clock clockwise (at least 3 categories), radial
    axis min(0, smallest)..largest on nice ticks (~4 steps, `nice`) or manual value bounds;
    polygon grid and spokes in the faded text color, tick values right of the top spoke,
    names outside; series filled at 15% (`fill_polygon`, `Overlay.fills`) with outline and
    optional markers; empty cells count as the axis minimum; legend upper right.
  - Dialog: the Type field shows the current type (`‹ waterfall ›  9 of 13`), cycled with
    left/right; fields per type (`shows`): round types (pie, doughnut, radar) have no axis
    titles, gridlines or data labels; radar keeps value bounds, markers, legend; box has no
    legend; waterfall no log scale; bubble shares the scatter x fields. A hint line explains
    the special data layouts (pie, doughnut, bubble, box, waterfall, radar).
- **Remaining options** (decided 2026-12-15):
  - Error bars (`Chart.error_bars`: none, fixed, percent, stddev, stderr; amount
    `Scale.error_amount`, defaults 1 / 5% / 1 sd): `ErrorBars::sizes` per value (sample sd
    of the series); drawn as ± lines with caps in the text color at 85% along the value
    axis (line, column/bar unstacked at the bar center, scatter, bubble, combo); their ends
    are part of the automatic scale; on log axes an end <= 0 goes to the axis bottom.
  - Moving average trendline (`Trend::MovingAverage`, `Chart.period` >= 2, default 2):
    `moving_average` in data order from the first full period, dashed; legend
    `N per. Mov. Avg. (name)` (`trend_label`); no equation.
  - Step lines (`Chart.steps`, line and combo lines): steps-post (a value holds until the
    next point's x); markers only at the data points.
  - Legend position (`Chart.legend_pos`: auto, the four corners, right, bottom;
    `LegendPlace`): right/bottom are outside the plot, which is made smaller by the
    legend's size (`legend_size`, measured before building: series names, trendline
    labels; bottom lays the entries side by side). Radar: corners only. Dialog: one field
    cycling `no`, `auto`, the positions.
  - Series colors (`Chart.series_colors`: per data series an index into `COLOR_NAMES`, the
    10 tab10 colors, `None` = cycle; `series_color`). Dialog: a row per series with the
    combo style (combo) and the color (not pie, doughnut, waterfall); fields
    `SERIES0 + 2·i (+1)`. File `colors: [auto, red]` (trailing autos dropped).
  - Data on another sheet (`Chart.data_sheet`: `None` = own, a name, empty = deleted;
    text `Data!A1:C13`, `'My Data'!…`, `#REF!A1:C13`; `data_range_text`,
    `parse_data_range` via the formula parser). The app resolves it
    (`data_sheet_index`) for drawing, export, layout guess and series names; OK refuses a
    missing sheet and drops the own sheet's name. Renaming the data sheet renames it,
    deleting it empties it (no revival by a new sheet of that name), inserting/deleting
    rows/columns there moves the range (removed when all deleted); `shift_chart` leaves
    other-sheet ranges alone; cut/paste of a block containing the whole range moves it
    (to the target sheet's name, `None` if that is the chart's sheet). All via
    `App::rewrite_charts` (`SetCharts` per sheet, part of the same undo step).
  - Sixel/iTerm2 (`graphics::Mode::Image`, chosen when the picker finds no Kitty support
    but Sixel or iTerm2): images are rendered to RGB (`pixels`), the visible part of each
    chart (cells of the most common screen offset, so a chart split by frozen panes shows
    its larger part) is cropped and given to `ratatui-image`'s `Image` widget (protocols
    cached per placement). Painted images stay on screen, so the main loop clears and
    redraws when placements change (`placements_changed`); charts are hidden while a menu
    or dialog is open; no cursor hole. Not tested on a real Sixel terminal yet.
- **Number formats** (decided 2026-12-15): `RenderJob.formats` (`chart::NumFormats`): per
  series the display format of its first number cell, the format of the first number of
  the label cells (scatter x), and the `NumberSettings`; set by `App::chart_job`, part of
  the image hash. Axis ticks and data labels use `format::display_value`; plain formats
  (general, no decimals/grouping) keep the compact style (`tick` for axes, 4 significant
  digits for labels, `1e7` on log axes). Value axis: first series on it; right axis: its
  first series; scatter x: the x values; histogram x: the values (counts plain). 100%
  stacking keeps `%` shares; trendline equations stay plain. The number of horizontal
  axis labels is fitted to their formatted width (`fit`, at most 8 numeric / 12
  categories / 6 values).
- **Copy, paste, duplicate, export** (decided 2026-12-15): `copy_chart` (`<leader> p c`,
  chart mode `ctrl+c`) keeps the chart and its sheet in `App.chart_clip`; `paste_chart`
  (`<leader> p v`) adds it with the anchor at the cursor (any sheet; on another sheet the
  same range of that sheet is shown, the status line says so); `duplicate_chart`
  (`<leader> p u`, chart mode `ctrl+d`) adds a copy offset by 1 column and 2 rows. Each is
  one undo step and selects the new chart. `export_chart` (`<leader> p p`, chart mode
  `ctrl+e`, command `export_chart [file]`/`export_chart! file`) writes the chart at the
  cursor (or the first) as PNG at twice the terminal cell size (9 x 18 px cells without
  graphics), theme colors; prompt `PromptKind::ExportChart` suggests
  `<stem>-<sheet>-chart<N>.png`, adds `.png`, asks before overwriting (like CSV export);
  written atomically (`file::write_bytes_atomic`).
- **Own text rasterizing** (decided 2026-12-15): data labels, pie labels and the legend
  (box, samples, names) are drawn by `chart::draw_text` / `draw_legend` directly into the
  RGB buffer with `ab_glyph` (direct dependency, same version as plotters'): glyphs are
  placed on an exact baseline. plotters' ab_glyph backend truncates each glyph's vertical
  offset towards zero, which lifts a `.` by a pixel at small sizes (reads like `18·57`).
  Axis ticks and titles are still drawn by plotters. There is no second plotters pass.
- **Gridlines** (decided 2026-12-15): `Chart.grid` (`chart::Grid`: `none` default like
  matplotlib, `value` = at the value axis ticks, horizontal or vertical for `bar` charts,
  `both`); not for pies. plotters' mesh bold lines at the major ticks (`fg` at 18% over the
  background, 1 px, light lines transparent), drawn before the data so they lie under it.
  Dialog field Gridlines (`none` / `value axis` / `both axes`), file `grid: value|both`.
- **Trendlines** (decided 2026-12-15, scatter charts only): `Chart.trend` (`chart::Trend`:
  none, linear, exponential, logarithmic, power, polynomial of order 2) and
  `trend_equation`. Per series a least-squares fit (`chart::Fit`): exponential,
  logarithmic and power are linear fits of ln(y) / ln(x) (R² of the transformed fit, the
  usual definition); polynomial solves the 3x3 normal equations on x centered at its mean.
  Data that does not allow the fit (fewer than 2 points, 3 for polynomial; equal x;
  logarithm of values <= 0) gives no trendline. Drawn dashed (`dashes`, dash 3.7 x and gap
  1.6 x the line width, like matplotlib's `--`) in the series' color, sampled at 200 x
  positions across the x axis (values far outside the plot cut off), clipped to the plot.
  Legend entry named `Linear (Sales)`, with a dashed sample; with
  `trend_equation` it adds `: y = ..., R² = 0.1234` (4 significant digits, `chart::sig`;
  zero terms such as rounding residue are left out) and the legend is shown even when
  switched off. Dialog: Trendline (cycled, one value shown) and "Equation, R²" (only with a
  trendline). File: `trendline: linear|...`, `trend_equation: true` (only when set;
  unknown types are load errors).
- **Combo charts** (decided 2026-12-15): per series a `chart::SeriesStyle` (`line`:
  column or line, `right`: left or right value axis) in `Chart.combo`; missing entries use
  `SeriesStyle::of`: like the usual "clustered column - line on secondary axis", the last
  series (of more than one) is a line on the right, the others columns on the left. The
  dialog keeps one style per current series (`ChartDialog::set_series`, names from the data
  via `Chart::series_names`, refreshed by the app after every dialog key; new series get
  the default, styles stay by position).
  - Each axis scales to its own series (`auto_range`; column series make it start at 0);
    the right axis has its own bounds (`Scale::value2_min/max`) and title (`y2_title`).
    Right-axis values are mapped linearly into left-axis units and drawn by the normal
    column/line code; plotters' secondary coordinates (`set_secondary_coord`,
    `configure_secondary_axes`) only draw the right tick labels and title. If every series
    is on the right, there is only one (left) axis.
  - Column series share the category width (slot per column series); lines (and markers,
    `markers` applies to the line series) are stroked on top. No stacking.
  - Legend names of right-axis series get ` (right)`.
  - Dialog: Left/Right axis title, Left/Right axis bounds, then one row per series cycling
    `column, left` / `column, right` / `line, left` / `line, right`. Bounds are shown as one
    line per axis (min and max fields); the dialog scrolls when taller than the screen.
- **Axis scaling** (decided 2026-12-15): automatic by default (data range plus 5% margins;
  bars include 0). Optional manual bounds per chart: `value_min`/`value_max` for the value
  axis (y; x of `bar` charts) and `x_min`/`x_max` for scatter charts only (the others have
  categories there). Each bound may be set alone; a single bound beyond the data keeps
  min < max by using the data's span (at least 1) on the other side (`chart::bounded`).
  Both set: min must be below max, finite (dialog and loader refuse otherwise). Data outside
  is clipped at the plot area. Chart dialog: fields Value min/max (and X min/max, shown
  only for scatter), empty = automatic (shown dimmed `auto`), number characters only, `.`
  or `,` as decimal point.
- **Lines are not drawn by plotters** (decided 2026-12-15): plotters turns a thick path into
  one polygon of its two offset outlines with whole-pixel vertices and mitred corners, so
  the width varies. Data lines (width ~ font/8, at least 1.5 px, clipped inside the frame)
  and legend line samples are stroked by `chart::stroke`: per pixel the distance to the
  nearest segment gives the coverage (antialiased, constant width, round joins and caps),
  the maximum over segments is blended once. Order: plotters (background, axes, bars,
  points, frame) -> strokes -> legend box/names/samples (own code, second plotters pass) ->
  legend line samples.
- **Display** (`graphics.rs`): Kitty Unicode placeholders. Each image is transmitted once as
  PNG (`a=T,U=1,f=100,c=,r=`, 4096-char base64 chunks, wrapped for tmux passthrough) and
  every covered screen cell gets `U+10EEEE` + row/column/id-high-byte diacritics with the
  id's low 24 bits as foreground color. So charts clip at the table edges and split at
  frozen panes without retransmission, and the placeholders go through ratatui's buffer and
  tmux like text. Images are rendered and transmitted before each frame
  (`App::prepare_charts`, keyed by a hash of data, settings, pixel size and colors); unused
  images beyond 16 are deleted (`a=d,d=I`), all of them at exit. Ids carry a per-process
  high byte so several instances in one terminal do not clash.
- **Without Kitty graphics** (no answer to the query, or tests) a chart is a box with its
  title and "Not working in this terminal" (decided 2026-12-15). Sixel/iTerm2 are not used.
- tmux: `ratatui-image` detects it and sets `allow-passthrough on` for the pane.
- The cursor cell shows through a chart (outside chart mode), so editing under a chart works.
- **Mouse**: drag to move, bottom-right corner to resize (see "Mouse").
- **Chart mode** (`<leader> p s`, Data › Select chart): selects the chart at the cursor, or
  the first one. Arrows move the anchor by one cell, `shift+left/right` resize by 2
  columns, `shift+up/down` by 1 row, `tab`/`backtab` switch charts, `enter` opens the Chart
  dialog, `delete` deletes, `esc` ends. The selected chart gets a frame one cell outside it
  (`cell_selected` style); the hidden cursor follows its anchor so it stays in view; the
  status line shows size, anchor and keys. The whole session (moves, resizes) is one undo
  step (`Op::SetCharts`, old/new list), and the cursor returns where it was.
- **Chart dialog** (`<leader> p n` new, `<leader> p e` edit, mode `CHART SETUP`, dialog
  keymap): Type, Data (text), Series in, Names in, Labels in, Title (text), X/Y axis title,
  right axis title, Legend, Gridlines, Data labels, Stacking, Markers, Lines, Trendline,
  Log scale, Log scale (x), Bin width, Equation/R², value/right/x axis
  bounds, series styles (as the type allows). New
  charts take the selection, or the current region around the cursor (an empty cell gives
  a hint); `enter` places a new chart two columns right of its data and selects it (chart
  mode). Each OK is one undo step. `<leader> p d` deletes the chart at the cursor.
- Sorting needs nothing (the range stays, the chart shows the new order). Cut/paste,
  renames, row/column changes of a data sheet: see "Remaining options".
- File: per sheet `charts:`, e.g.
  `- { type: line, data: A1:C13, anchor: E2, size: 60x18, header: true, labels: true,
  title: Sales }`; `series_in: rows`, `legend: false`, `x_title`, `y_title`, `y2_title`,
  `grid: value|both`, `stacking: stacked|percent`, `markers: true`, `trendline`,
  `data_labels`, `log_scale`, `x_log`, `lines`, `bin_width`, `steps`, `error_bars`,
  `error_amount`, `period`, `legend_position`, `colors`, `data: Sheet!A1:C13`, `trend_equation`, `series: [{ type: column|line, axis:
  left|right }, ...]` (combo) and the bounds `value_min`, `value_max`, `value2_min`,
  `value2_max`, `x_min`, `x_max` only when set. Bad series types/axes are load errors. Unknown types, bad
  ranges/anchors and sizes out of range are load errors.

### Copy and paste

Concept (2026-12-09), implemented.

- `ctrl+c` copy, `ctrl+x` cut, `ctrl+v` paste (content and format). Paste special:
  `<leader> v c` content only, `<leader> v f` format only, `<leader> v v` both. Edit menu: Copy,
  Cut, Paste, Paste content only, Paste format only.
- The clipboard is internal and holds a rectangle of cells: raw content plus the **effective**
  format of each cell (cell, range and sheet levels resolved, theme excluded), so what you see is
  what you paste. Pasting a format writes it as cell-level format.
- Paste target: the cursor (top-left of the selection) is the top-left corner of the pasted
  block. A single copied cell pasted into a multi-cell selection fills the whole selection.
- Formulas are adjusted on paste: relative parts of references move by the offset
  between source and target, `$` parts stay. A reference moved outside the sheet becomes `#REF!`.
- Cut + paste **moves the block** (decided 2026-12-09), also to another sheet:
  - the block is pasted at the cursor in its own size (no fill), with the content as it is at
    paste time (it may have changed since the cut), and the source is cleared;
  - references in all formulas of the workbook that point into the block follow it (`$` or
    not; a range only if it lies completely inside the block), getting a sheet prefix when the
    block went to another sheet;
  - formulas inside the block keep pointing at the same cells: references into the block
    move along, others stay (with a prefix for the old sheet if the block changed sheets);
  - references to cells the block was pasted over (outside the source) become `#REF!`;
  - range formats and conditional rules go with the cells (decided 2026-12-09): each one is
    split at the block's border into up to four staying rectangles plus the part inside,
    which moves (range formats appended to the target's list, rules put at the top of it).
    Split rules keep formatting the same cells: relative references in their formulas shift
    to the part's top-left, banding swaps odd/even when the part starts an odd number of
    rows/columns in, and formulas of moved parts follow the block like formulas in it.
    Rules lose the area pasted over; range formats there stay (the pasted cell
    formats override them);
  - paste content only / format only after a cut moves only that part (references are
    updated only when content moves).
  Implemented with `formula::BlockMove` and `move_references`.
- Content only: formats at the target stay. Format only: contents at the target stay.
- A paste (including the clearing of a cut source) is one undo step.
- After pasting, the pasted area is selected. A cut can be pasted once (then the clipboard is
  empty).
- Pasted formats are stored without the attributes the target cell inherits anyway.
- Implementation: `formula::shift_references` rewrites the formula source text (spacing and
  case stay; shifted references are written upper case, a range as `A1:B2`). A reference or
  range moved off the sheet becomes `#REF!`, together with its sheet prefix. `#REF!` is a
  literal in formulas (lexer token, `Expr::RefError`) that evaluates to the `#REF!` error.
- **System clipboard** (`clipboard.rs`), as tab-separated values (fields with tab,
  line end or `"` are quoted, `""` escapes):
  - Copy/cut also send the selection's displayed (formatted) values to the system clipboard
    with the OSC 52 terminal sequence (app `outbox`, written by the main loop). Setting
    `system_clipboard: true` in `config.yaml` (default); tmux needs `set -g set-clipboard on`.
    Terminals without OSC 52 ignore it.
  - Terminal paste (`Ctrl+Shift+V`, middle click; Shift+middle click while the mouse is
    on) arrives as bracketed paste (enabled at startup). In Navigate mode the text fills cells from the selection's top-left on (one
    undo step, pasted area selected), each field read like typed input (numbers with the
    configured separators, `=` formulas, `'` text). In Edit mode and prompts it is typed;
    tabs and inner line ends become spaces, a trailing line end is dropped. `\r\n`, `\n` and a
    lone `\r` (what terminals send) all end a row.
  - `Ctrl+V` keeps using the internal clipboard (formats, formula shifting, moves).

### Menu

- Menus (in `menu.rs`): **File** (New, Open…, Save, Save as…, Import…, Export…, Export CSV…,
  Print to PDF…, Recover autosave, Command…, Settings…, Help…, Quit), **Edit** (Undo, Redo, Cut, Copy,
  Paste, Paste content only, Paste format only, Format painter, Insert rows, Insert
  columns, Delete rows,
  Delete columns, Edit cell, Clear contents, Fill down, Fill right, Fill down by series, Fill
  right by series, Find…, Replace…, Find next, Find previous, Go to…, Go to first cell,
  Edit note…, Delete note), **Sheet** (New sheet, Rename sheet…, Delete sheet, Move left,
  Move right, Next sheet, Previous sheet, Freeze/unfreeze panes, Freeze top row, Freeze
  first column, Split/unsplit panes, Next pane, Previous pane), **Format** (Bold, Italic, Underline, Clear formatting, Format…, Ranges…,
  Add conditional rule…, Conditional formats…, Column wider, Column narrower, Fit column
  width, Wrap text, Merge cells, Merge and center, Unmerge cells, Row taller, Row shorter,
  Auto row height, Border outline, Borders all,
  Border bottom, No borders, Hide rows, Hide columns, Unhide, Unhide all), **Data** (Sort ascending, Sort
  descending, Sort…, Remove duplicates…, Text to columns…, Subtotals…, Remove subtotals,
  AutoFilter on/off, Filter
  column…, Clear filters | Format as table…, Convert table to range, Pivot table…, Edit
  pivot table…, Refresh pivot tables, Delete pivot table | Group rows, Group columns,
  Ungroup rows, Ungroup columns, Collapse group, Expand group | Goal seek…, Solver…,
  Calculation options…, Refresh links | Validation…, Pick from list… | New chart…, Select
  chart, Edit chart…, Delete chart, Copy chart, Paste chart, Duplicate chart, Export chart
  as PNG… | Define name…, Names…). Items whose letters are all taken have no accelerator
  (Replace…, Edit note…, Delete note, Filter column…, Names…, the border, wrap, merge, row
  height, duplicates, text to columns, pivot, most group items, Solver…, Convert table to
  range).
  Items without an action are shown disabled (none at the moment).
- Every item runs a navigate-mode action; there is no menu-only logic. `New` asks for
  confirmation like `Open`/`Quit` when there are unsaved changes.
- `&` in a label marks the accelerator letter (underlined). Accelerators are unique per menu and
  the `alt+` defaults match the title accelerators (checked by tests).
- The drop-down opens under its title, over the edit line and table, with a border; each item
  shows its current key binding right aligned. Separators join the border (`├──┤`).
- A drop-down taller than the space between the menu bar and the status line (which stays
  visible) scrolls: it shows a window of items
  that follows the selected item (moved just enough to keep it visible, also when wrapping),
  with `▲` / `▼` on the top / bottom border when items are hidden. The offset is UI state
  (`App.menu_scroll`, per open menu).
- Rendering note: highlights (`menu_active`, `menu_selected`) replace the bar/menu style rather
  than being layered on it, so a reversed bar does not stay reversed under the highlight.
- Known terminal limitation: `Esc` immediately followed by an `Alt+` key can arrive as one
  `Alt+Esc` sequence.

### Undo / Redo

- Command pattern: every change to the workbook is an operation that can be applied and
  reverted (set cell, set style, insert/delete row/column, add/rename/delete sheet, ...).
- Operations that belong together (e.g. paste of a range, delete row) are grouped into one undo
  step.
- Linear history: a new change after undo clears the redo stack.
- History depth configurable in `config.yaml` (default 1000 steps).
- Default keys: `Ctrl+Z` undo, `Ctrl+Y` redo.
- Cursor position is restored on undo/redo to the location of the change.
- Implementation (`history.rs`): `Op` (`SetCell`, `SetCharts`, `AddSheet`, ...) with `apply`/`revert`;
  a `Step` is a group of ops plus the cursor location. Ops refer to sheets by `SheetId`, so they
  stay valid when sheets move; undoing `AddSheet` removes the sheet and redo re-inserts it with
  the same id.
- Entering the same content a cell already has is not recorded.
- "Modified" is tracked by the id of the top undo step at save time, so undoing back to the saved
  state counts as unmodified.

### Multiple sheets

- A workbook contains one or more sheets, each with a unique name.
- Sheet tabs are shown in the tab line below the table. When they do not fit, the line
  starts at a later tab so the active one is shown, with `‹` / `›` marks where tabs are
  left out (decided 2026-12-16). A left click on a tab switches to it (also from chart
  mode, which it ends), on `‹` / `›` to the previous / next sheet; the UI records the tab
  x ranges and the line in `App.sheet_tabs`.
- Actions: add, rename, delete, move, switch (`Ctrl+PageUp`/`Ctrl+PageDown` by default).
  All implemented and undoable, each as one step:
  - add (`Shift+F11`, named `SheetN`);
  - rename (`<leader> s r`, prompt in the status line). Names are unique case-insensitively;
    formulas in all sheets that refer to the old name are rewritten (`'My Data'!A1`, quoted
    when needed);
  - delete (`<leader> s d`, no confirmation because it can be undone; the message names the
    undo key). Undo restores content, formats, ranges and the sheet's id;
  - move left/right (`ctrl+shift+pageup/pagedown`, `<leader> s H/L`), not past the ends;
  - switch.
- Each sheet remembers its own cursor and scroll position.
- The last sheet cannot be deleted.
- Formulas can reference other sheets (`Sheet2!A1`). Renaming a sheet updates references;
  deleting a referenced sheet turns those references into `#REF!` (rewritten in the formula
  text, so a later sheet with the same name does not revive them). Formula text rewriting
  lives in `formula/refs.rs` (`rewrite_references` and its users).

## Rules for the LLM

- All decisions are stored into CLAUDE.md
- CLAUDE.md is the source of truth 



## Modeline For Vi

vim: tw=100 cc=+0 ts=2 et dy=uhex wrap
