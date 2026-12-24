# Settings and themes

## The Settings dialog

`<leader> o` (File › Settings…) changes the most important settings:

| Setting | Choices |
|---|---|
| Theme | `default` and all themes in the `themes/` folder; shown immediately while you choose |
| Leader key | e.g. `ctrl+space` (default), `ctrl+t`, `f9`: a key with ctrl/alt or a special key, not already used for something else |
| Decimal separator | `.` or `,` |
| Thousands | `,` `.` space `'` or none (must differ from the decimal separator) |
| Currency symbol | written as is, e.g. `$`, `€`, ` kr` (with a space) |
| Currency position | before or after the number |
| Date format | `yyyy-mm-dd`, `dd.mm.yyyy`, `dd/mm/yyyy`, `mm/dd/yyyy` (also used for typing dates; ISO can always be typed) |
| Undo steps | how many steps are kept |
| Key timeout (ms) | how long to wait for the next key of a key sequence (100..10000) |
| System clipboard | on/off: copy also to the system clipboard (OSC 52) |
| Mouse | on/off: click cells and menus, scroll, drag charts, right-click context menu. While on, the terminal's text selection, middle-click paste and right-click menu need `Shift` |
| Autocomplete | on/off: suggest the rest of a text from the column while typing (see [Autocomplete](editing.md#autocomplete)) |
| Autosave (min) | minutes between autosaves of unsaved changes into a recovery file, 0 = off, at most 120 (see [Autosave](data-and-files.md#autosave-and-recovery)) |
| Backup on save | on/off: keep the previous version as `<file>.bak` when saving |

A preview line shows a number, an amount and a date with your choices. `Enter` saves and
applies everything immediately, `Esc` cancels (and restores the previous theme).

Settings are stored in `config.yaml`; only the changed lines are rewritten, your comments and
key bindings stay.

## The configuration folder

| Build | Folder |
|---|---|
| installed / release | `~/.config/calcrs/` (or `$XDG_CONFIG_HOME/calcrs/`) |
| debug (`cargo run` during development) | `dev-config/` in the source folder |
| any, when set | `$CALCRS_CONFIG_DIR` |

It contains `config.yaml`, the folder `themes/` and the folder `autosave/` (recovery files
of unsaved changes, see [Autosave](data-and-files.md#autosave-and-recovery)). A config folder from the app's former
name (`~/.config/sheet/`) is copied to `~/.config/calcrs/` on the first start.

On the first start a fully commented `config.yaml` is created that also lists all default
key bindings. A broken setting never stops the app: the problem is shown in the status line and the default is used.

## Themes

Shipped themes: `default` (built in, basic terminal colors), `dark`, `light`, `tokyo-night`.
Choose one in the Settings dialog or with `theme: <name>` in `config.yaml`.

Missing shipped themes are written into `themes/` at every start; files that already exist
are never overwritten, so your changes to them stay.

### Your own theme

Copy a theme, e.g. `themes/dark.yaml` to `themes/mine.yaml`, change it, and choose `mine`.

```yaml
menu:          { fg: "#d8dee9", bg: "#3b4252" }
cell:          { fg: "#e5e9f0", bg: "#2e3440" }
cell_cursor:   { fg: "#2e3440", bg: "#88c0d0" }
cell_error:    { fg: "#bf616a", bold: true }
palette:
  red: "#bf616a"
  # ...
```

- Colors: `"#rrggbb"`, a number 0..255, or a name (`red`, `light_blue`, `darkgray`,
  `default`, ...). Attributes: `bold`, `italic`, `underline`, `reverse`.
- Elements: `menu`, `menu_key` (underlined letters), `menu_active` (open menu title),
  `menu_selected`, `menu_disabled`, `help_code`, `edit_address`, `edit_content`, `header`,
  `header_active` (headers of the selection), `cell`, `cell_cursor`, `cell_selected`,
  `cell_error`, `tabs`, `tab_active`, `status`, `chart` (chart images: `fg` text and axes,
  `bg` background, `#rrggbb` only; default black on white). Elements left out use the
  built-in default.
- `palette:` (optional) defines the 16 colors of the cell formats (`black`, `red`, …,
  `bright_white`) on 24 bit terminals; without it the terminal's own colors are used.

## Your own key bindings

Key bindings are changed in `config.yaml`, per mode (`navigate`, `edit`, `menu`, `dialog`,
`chart`; prompts use `edit`):

```yaml
keymap:
  navigate:
    "<leader> t": next_sheet        # leader, then t
    "ctrl+g g": goto_first_cell     # a key sequence
    "f5": fill_down
    "ctrl+r": null                  # remove a default binding
  edit:
    "ctrl+e": cursor_line_end
```

- Keys: `ctrl+`, `alt+`, `shift+` with a character or a key name: `enter`, `esc`, `tab`,
  `backtab`, `backspace`, `delete`, `insert`, `home`, `end`, `pageup`, `pagedown`, `up`,
  `down`, `left`, `right`, `space`, `f1`..`f12`. Several keys separated by spaces form a
  sequence.
- A binding must start with ctrl/alt or a special key: plain characters always type text. The
  one exception is `:` in navigate mode, which opens the command line; `":": null` makes it
  type text again.
- Your entries are added to the defaults. The action names are those of the
  [key reference](keys.md) and the [command reference](commands.md); the generated
  `config.yaml` lists every default binding.
- Invalid entries are skipped with a message in the status line.
- Tip: keep away from keys your terminal, tmux (e.g. its prefix) or window manager use.
