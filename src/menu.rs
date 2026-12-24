//! Menu bar content. Each item runs a navigate-mode action, so menus, key bindings and any later
//! command line share the same action layer. `&` marks the accelerator letter.

use crate::keymap::Action;

pub struct MenuItem {
  pub label: &'static str,
  /// `None`: not available (shown disabled).
  pub action: Option<Action>,
}

pub struct Menu {
  pub title: &'static str,
  pub items: &'static [MenuItem],
}

/// Separator line between groups of items.
pub const SEPARATOR: &str = "-";

const fn item(label: &'static str, action: Action) -> MenuItem {
  MenuItem {
    label,
    action: Some(action),
  }
}

const fn sep() -> MenuItem {
  MenuItem {
    label: SEPARATOR,
    action: None,
  }
}

/// An item that is not available yet (shown disabled).
#[cfg(test)]
const fn todo(label: &'static str) -> MenuItem {
  MenuItem {
    label,
    action: None,
  }
}

/// The context menu of cells (right click, `shift+f10`): editing and formatting of the
/// selection, or of the clicked cell.
pub static CONTEXT: Menu = Menu {
  title: "Cell",
  items: &[
    item("Cu&t", Action::Cut),
    item("&Copy", Action::Copy),
    item("&Paste", Action::Paste),
    item("Paste format onl&y", Action::PasteFormat),
    item("Format painter", Action::FormatPainter),
    sep(),
    item("&Bold", Action::ToggleBold),
    item("&Italic", Action::ToggleItalic),
    item("&Underline", Action::ToggleUnderline),
    item("&Wrap text", Action::ToggleWrap),
    item("Merge and center", Action::MergeCenter),
    item("Unmerge cells", Action::Unmerge),
    sep(),
    item("Border &outline", Action::BorderOutline),
    item("Borders &all", Action::BorderAll),
    item("Border botto&m", Action::BorderBottom),
    item("No bor&ders", Action::BorderNone),
    sep(),
    item("&Format…", Action::FormatDialog),
    item("C&lear formatting", Action::ClearFormat),
    item("Add conditional rul&e…", Action::NewConditionalRule),
    sep(),
    item("Insert &rows", Action::InsertRows),
    item("Insert column&s", Action::InsertCols),
    item("Delete rows", Action::DeleteRows),
    item("Delete colum&ns", Action::DeleteCols),
    sep(),
    item("Edit note…", Action::EditNote),
  ],
};

pub static MENUS: &[Menu] = &[
  Menu {
    title: "&File",
    items: &[
      item("&New", Action::NewFile),
      item("&Open…", Action::Open),
      sep(),
      item("&Save", Action::Save),
      item("Save &as…", Action::SaveAs),
      item("&Import…", Action::ImportData),
      item("&Export…", Action::ExportData),
      item("Export &CSV…", Action::ExportCsv),
      item("&Print to PDF…", Action::PrintPdf),
      item("&Recover autosave", Action::RecoverAutosave),
      sep(),
      item("Co&mmand…", Action::Command),
      item("Se&ttings…", Action::Settings),
      item("&Help…", Action::Help),
      sep(),
      item("&Quit", Action::Quit),
    ],
  },
  Menu {
    title: "&Edit",
    items: &[
      item("&Undo", Action::Undo),
      item("&Redo", Action::Redo),
      sep(),
      item("Cu&t", Action::Cut),
      item("C&opy", Action::Copy),
      item("&Paste", Action::Paste),
      item("Paste co&ntent only", Action::PasteContent),
      item("Paste form&at only", Action::PasteFormat),
      item("Format painter", Action::FormatPainter),
      sep(),
      item("&Insert rows", Action::InsertRows),
      item("Insert co&lumns", Action::InsertCols),
      item("&Delete rows", Action::DeleteRows),
      item("Delete colu&mns", Action::DeleteCols),
      sep(),
      item("&Edit cell", Action::EditCell),
      item("&Clear contents", Action::ClearCell),
      item("Fill do&wn", Action::FillDown),
      item("Fill rig&ht", Action::FillRight),
      item("Fill down &by series", Action::FillSeriesDown),
      item("Fill right b&y series", Action::FillSeriesRight),
      sep(),
      item("&Find…", Action::Find),
      item("Replace…", Action::Replace),
      item("Find ne&xt", Action::FindNext),
      item("Find pre&vious", Action::FindPrev),
      item("&Go to…", Action::GoTo),
      item("Go to fir&st cell", Action::FirstCell),
      sep(),
      item("Edit note…", Action::EditNote),
      item("Delete note", Action::DeleteNote),
    ],
  },
  Menu {
    title: "&Sheet",
    items: &[
      item("&New sheet", Action::NewSheet),
      item("&Rename sheet…", Action::RenameSheet),
      item("&Delete sheet", Action::DeleteSheet),
      sep(),
      item("Move &left", Action::MoveSheetLeft),
      item("Move r&ight", Action::MoveSheetRight),
      sep(),
      item("Ne&xt sheet", Action::NextSheet),
      item("&Previous sheet", Action::PrevSheet),
      sep(),
      item("&Freeze/unfreeze panes", Action::FreezePanes),
      item("Freeze &top row", Action::FreezeTopRow),
      item("Freeze first &column", Action::FreezeFirstColumn),
      sep(),
      item("&Split/unsplit panes", Action::SplitPanes),
      item("Next pan&e", Action::NextPane),
      item("Previ&ous pane", Action::PrevPane),
    ],
  },
  Menu {
    title: "F&ormat",
    items: &[
      item("&Bold", Action::ToggleBold),
      item("&Italic", Action::ToggleItalic),
      item("&Underline", Action::ToggleUnderline),
      sep(),
      item("&Clear formatting", Action::ClearFormat),
      sep(),
      item("&Format…", Action::FormatDialog),
      item("&Ranges…", Action::RangeManager),
      item("&Add conditional rule…", Action::NewConditionalRule),
      item("Con&ditional formats…", Action::ConditionalFormats),
      sep(),
      item("Column &wider", Action::WidenColumn),
      item("Column &narrower", Action::NarrowColumn),
      item("Fi&t column width", Action::FitColumn),
      item("Wrap text", Action::ToggleWrap),
      item("Merge cells", Action::MergeCells),
      item("Merge and center", Action::MergeCenter),
      item("Unmerge cells", Action::Unmerge),
      item("Row taller", Action::RowTaller),
      item("Row shorter", Action::RowShorter),
      item("Auto row height", Action::RowAuto),
      sep(),
      item("Border outline", Action::BorderOutline),
      item("Borders all", Action::BorderAll),
      item("Border bottom", Action::BorderBottom),
      item("No borders", Action::BorderNone),
      sep(),
      item("&Hide rows", Action::HideRows),
      item("Hide colu&mns", Action::HideCols),
      item("Unhid&e", Action::Unhide),
      item("Unhide a&ll", Action::UnhideAll),
    ],
  },
  Menu {
    title: "&Data",
    items: &[
      item("Sort &ascending", Action::SortAscending),
      item("Sort &descending", Action::SortDescending),
      item("&Sort…", Action::SortDialog),
      item("Remove duplicates…", Action::RemoveDuplicates),
      item("Text to columns…", Action::TextToColumns),
      item("Subtotals…", Action::Subtotals),
      item("Remove subtotals", Action::RemoveSubtotals),
      item("Auto&Filter on/off", Action::AutoFilter),
      item("Filter column…", Action::FilterColumn),
      item("Clea&r filters", Action::ClearFilters),
      sep(),
      item("Format as ta&ble…", Action::FormatTable),
      item("Convert table to range", Action::RemoveTable),
      item("Pivot table…", Action::NewPivot),
      item("Edit pivot table…", Action::EditPivot),
      item("Refresh pivot tables", Action::RefreshPivots),
      item("Delete pivot table", Action::DeletePivot),
      sep(),
      item("Group ro&ws", Action::GroupRows),
      item("Group columns", Action::GroupCols),
      item("Ungroup rows", Action::UngroupRows),
      item("Ungroup columns", Action::UngroupCols),
      item("Collapse group", Action::CollapseGroup),
      item("Expand group", Action::ExpandGroup),
      sep(),
      item("&Goal seek…", Action::GoalSeek),
      item("Solver…", Action::Solver),
      item("Calculation opt&ions…", Action::CalcOptions),
      item("Refresh lin&ks", Action::RefreshLinks),
      sep(),
      item("&Validation…", Action::Validation),
      item("&Pick from list…", Action::PickFromList),
      sep(),
      item("New &chart…", Action::NewChart),
      item("Se&lect chart", Action::SelectChart),
      item("&Edit chart…", Action::EditChart),
      item("Dele&te chart", Action::DeleteChart),
      item("C&opy chart", Action::CopyChart),
      item("Paste c&hart", Action::PasteChart),
      item("D&uplicate chart", Action::DuplicateChart),
      item("E&xport chart as PNG…", Action::ExportChart),
      sep(),
      item("Define &name…", Action::DefineName),
      item("Names…", Action::NameManager),
    ],
  },
];

/// Split a label at its `&` marker: (before, accelerator char, after).
pub fn split_label(label: &str) -> (&str, Option<char>, &str) {
  match label.find('&') {
    Some(i) => {
      let rest = &label[i + 1..];
      match rest.chars().next() {
        Some(c) => (&label[..i], Some(c), &rest[c.len_utf8()..]),
        None => (&label[..i], None, ""),
      }
    }
    None => (label, None, ""),
  }
}

/// Label without the `&` marker.
pub fn plain_label(label: &str) -> String {
  let (a, c, b) = split_label(label);
  format!("{a}{}{b}", c.map(String::from).unwrap_or_default())
}

pub fn accelerator(label: &str) -> Option<char> {
  split_label(label).1.map(|c| c.to_ascii_lowercase())
}

impl MenuItem {
  pub fn is_selectable(&self) -> bool {
    self.action.is_some()
  }
}

impl Menu {
  /// Next selectable item from `from` in direction `step` (+1/-1), wrapping; `from` itself if
  /// nothing else is selectable.
  pub fn next_item(&self, from: usize, step: isize) -> usize {
    let n = self.items.len() as isize;
    (1..=n)
      .map(|k| (from as isize + step * k).rem_euclid(n) as usize)
      .find(|&i| self.items[i].is_selectable())
      .unwrap_or(from)
  }

  pub fn first_item(&self) -> usize {
    self
      .items
      .iter()
      .position(MenuItem::is_selectable)
      .unwrap_or(0)
  }

  /// Item whose accelerator is `c` (case-insensitive), if it is selectable.
  pub fn item_for_key(&self, c: char) -> Option<usize> {
    let c = c.to_ascii_lowercase();
    self
      .items
      .iter()
      .position(|it| it.is_selectable() && accelerator(it.label) == Some(c))
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::keymap::{Chord, KeyMode, Keymap};
  use std::collections::HashSet;

  #[test]
  fn labels() {
    assert_eq!(split_label("Save &as…"), ("Save ", Some('a'), "s…"));
    assert_eq!(plain_label("F&ormat"), "Format");
    assert_eq!(split_label("plain"), ("plain", None, ""));
  }

  #[test]
  fn accelerators_unique_per_menu() {
    let titles: Vec<_> = MENUS
      .iter()
      .map(|m| accelerator(m.title).unwrap())
      .collect();
    assert_eq!(titles.len(), titles.iter().collect::<HashSet<_>>().len());
    for m in MENUS.iter().chain([&CONTEXT]) {
      let keys: Vec<_> = m
        .items
        .iter()
        .filter_map(|i| accelerator(i.label))
        .collect();
      assert_eq!(
        keys.len(),
        keys.iter().collect::<HashSet<_>>().len(),
        "{}",
        m.title
      );
    }
  }

  #[test]
  fn default_alt_keys_match_title_accelerators() {
    let km = Keymap::default();
    let open = [
      Action::MenuFile,
      Action::MenuEdit,
      Action::MenuSheet,
      Action::MenuFormat,
      Action::MenuData,
    ];
    for (m, a) in MENUS.iter().zip(open) {
      let key = format!("alt+{}", accelerator(m.title).unwrap());
      let chord = Chord::parse(&key).unwrap();
      assert_eq!(
        km.lookup(KeyMode::Navigate, &[chord]).exact,
        Some(a),
        "{key}"
      );
    }
  }

  #[test]
  fn navigation_skips_separators_and_disabled() {
    let file = &MENUS[0];
    assert_eq!(file.first_item(), 0);
    assert_eq!(file.next_item(1, 1), 3, "skips separator");
    assert_eq!(file.next_item(0, -1), 15, "wraps to Quit");
    assert_eq!(file.item_for_key('Q'), Some(15));
    static ITEMS: [MenuItem; 3] = [todo("&Later"), sep(), todo("&Never")];
    let disabled = Menu {
      title: "&Test",
      items: &ITEMS,
    };
    assert_eq!(disabled.next_item(0, 1), 0, "nothing selectable");
    assert_eq!(disabled.item_for_key('l'), None);
  }
}
