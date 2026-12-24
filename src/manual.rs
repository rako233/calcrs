//! The built-in help: the pages of `doc/` cut into topics (one per heading), a fuzzy search
//! over them and their text laid out for the terminal.

use std::sync::OnceLock;

/// The pages, in the order of the contents list in `doc/README.md`.
const PAGES: &[(&str, &str)] = &[
  ("getting-started", include_str!("../doc/getting-started.md")),
  ("editing", include_str!("../doc/editing.md")),
  ("formulas", include_str!("../doc/formulas.md")),
  ("functions", include_str!("../doc/functions.md")),
  ("formatting", include_str!("../doc/formatting.md")),
  (
    "conditional-formatting",
    include_str!("../doc/conditional-formatting.md"),
  ),
  ("charts", include_str!("../doc/charts.md")),
  ("data-and-files", include_str!("../doc/data-and-files.md")),
  ("settings", include_str!("../doc/settings.md")),
  ("keys", include_str!("../doc/keys.md")),
  ("commands", include_str!("../doc/commands.md")),
];

/// One heading of the manual with the text below it.
pub struct Topic {
  pub title: String,
  /// Where it comes from: `function`, `command` or the title of its page.
  pub kind: String,
  /// Markdown, without the heading.
  body: String,
  /// Lower case, `_` and `-` as spaces.
  name: String,
  /// Lower case text to search in; empty for the lists of all functions and commands.
  text: String,
}

/// All topics in page order.
pub fn topics() -> &'static [Topic] {
  static TOPICS: OnceLock<Vec<Topic>> = OnceLock::new();
  TOPICS.get_or_init(|| {
    PAGES
      .iter()
      .flat_map(|(stem, md)| split(stem, md))
      .collect()
  })
}

/// Cut a page at its headings. A section includes its subsections; on the two reference
/// pages, where each entry is a topic, it ends at the next heading of any level.
fn split(stem: &str, md: &str) -> Vec<Topic> {
  let lines: Vec<&str> = md.lines().collect();
  let mut heads: Vec<(usize, usize, &str)> = Vec::new();
  let mut fence = false;
  for (i, l) in lines.iter().enumerate() {
    fence ^= l.trim_start().starts_with("```");
    let level = l.chars().take_while(|c| *c == '#').count();
    if !fence && (1..=3).contains(&level) && l[level..].starts_with(' ') {
      heads.push((i, level, l[level..].trim()));
    }
  }
  let page = heads.first().map_or("", |h| h.2);
  let entries = match stem {
    "functions" => Some("function"),
    "commands" => Some("command"),
    _ => None,
  };
  let mut out = Vec::new();
  for (k, &(at, level, title)) in heads.iter().enumerate() {
    let end = heads[k + 1..]
      .iter()
      .find(|h| level == 1 || entries.is_some() || h.1 <= level)
      .map_or(lines.len(), |h| h.0);
    let mut body = lines[at + 1..end].join("\n").trim().to_string();
    // A heading without text of its own: the names of its sections.
    if body.is_empty() {
      let below: Vec<String> = heads[k + 1..]
        .iter()
        .take_while(|h| h.1 > level)
        .filter(|h| h.1 == level + 1)
        .map(|h| format!("- {}", h.2))
        .collect();
      body = below.join("\n");
    }
    let kind = match entries {
      Some(e) if level == 3 => e,
      _ => page,
    };
    let index = entries.is_some() && title.starts_with("All ");
    let title: String = inline(title).into_iter().map(|(t, _)| t).collect();
    out.push(Topic {
      name: normal(&title),
      text: if index {
        String::new()
      } else {
        body.to_lowercase()
      },
      kind: kind.to_string(),
      title,
      body,
    });
  }
  out
}

fn normal(s: &str) -> String {
  s.to_lowercase().replace(['_', '-'], " ")
}

// ---- search

/// Topics matching all words of the query, best first; every topic for an empty query. Words
/// may be incomplete, misspelled or have letters left out; the text of a topic is searched
/// too, but counts less than its title.
pub fn search(query: &str) -> Vec<usize> {
  let words: Vec<String> = query
    .to_lowercase()
    .split_whitespace()
    .map(|w| {
      // `=SUM(` and `:go_to` as copied from a cell or the command line.
      w.trim_start_matches(['=', ':'])
        .trim_end_matches(['(', ')'])
        .to_string()
    })
    .filter(|w| !w.is_empty())
    .collect();
  let whole = normal(&words.join(" "));
  let mut hits: Vec<(u32, usize)> = topics()
    .iter()
    .enumerate()
    .filter_map(|(i, t)| {
      if words.is_empty() {
        return Some((0, i));
      }
      // Entries for several names: `STDEV, STDEV.S`.
      if t.name.split(", ").any(|n| n == whole) {
        return Some((10_000, i));
      }
      let mut sum = 0;
      for w in &words {
        sum += score(w, t)?;
      }
      let short = 50 - t.title.chars().count().min(50) as u32;
      Some((sum / words.len() as u32 * 10 + short, i))
    })
    .collect();
  // Stable: equal ones stay in page order.
  hits.sort_by_key(|(s, _)| std::cmp::Reverse(*s));
  hits.into_iter().map(|(_, i)| i).collect()
}

/// How well one word fits a topic (0..=900), `None` when it does not.
fn score(word: &str, t: &Topic) -> Option<u32> {
  let w = normal(word);
  if t.name.starts_with(&w) {
    return Some(900);
  }
  let starts = |text: &str| {
    text
      .match_indices(&w)
      .any(|(i, _)| !text[..i].ends_with(char::is_alphanumeric))
  };
  if starts(&t.name) {
    return Some(800);
  }
  if t.name.contains(&w) {
    return Some(600);
  }
  let n = w.chars().count();
  // Misspelled: one letter wrong, missing, extra or swapped (two in long words), also in
  // the beginning of a longer word.
  if n >= 4 {
    let allowed = if n >= 8 { 2 } else { 1 };
    let best = t
      .name
      .split(|c: char| !c.is_alphanumeric())
      .filter_map(|x| {
        let x: Vec<char> = x.chars().collect();
        (n - 1..=n + 1)
          .map(|k| distance(&w, &x[..k.min(x.len())]))
          .min()
      })
      .min();
    if let Some(d) = best.filter(|d| *d <= allowed) {
      return Some(500 - 50 * d as u32);
    }
  }
  // Letters left out: `srtdsc` for `sort_descending`. Short words fit too many titles this
  // way to count more than the text.
  let short = n >= 3 && is_subsequence(&w, &t.name);
  if short && n >= 5 {
    return Some(350);
  }
  if let Some(i) = t.text.find(word) {
    let word_start = !t.text[..i].ends_with(char::is_alphanumeric);
    return Some(if word_start { 300 } else { 200 });
  }
  short.then_some(100)
}

/// The letters of `w` in this order in `name`, beginning at the start of a word.
fn is_subsequence(w: &str, name: &str) -> bool {
  let first = w.chars().next();
  let mut before = ' ';
  for (i, c) in name.char_indices() {
    if Some(c) == first && !before.is_alphanumeric() {
      let mut rest = name[i..].chars();
      if w.chars().all(|x| rest.any(|y| y == x)) {
        return true;
      }
    }
    before = c;
  }
  false
}

/// Edit distance where swapping two neighbours counts as one change.
fn distance(a: &str, b: &[char]) -> usize {
  let a: Vec<char> = a.chars().collect();
  let mut rows = vec![(0..=b.len()).collect::<Vec<usize>>()];
  for i in 1..=a.len() {
    let mut row = vec![i];
    for j in 1..=b.len() {
      let change = usize::from(a[i - 1] != b[j - 1]);
      let mut d = (rows[i - 1][j] + 1)
        .min(row[j - 1] + 1)
        .min(rows[i - 1][j - 1] + change);
      if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
        d = d.min(rows[i - 2][j - 2] + 1);
      }
      row.push(d);
    }
    rows.push(row);
  }
  rows[a.len()][b.len()]
}

// ---- layout

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
  Text,
  Strong,
  Code,
  Heading,
}

/// A line of the laid out text: pieces with their look.
pub type TextLine = Vec<(String, Look)>;

/// Bold, code and links of Markdown text; links keep only their text.
fn inline(s: &str) -> TextLine {
  let mut out: TextLine = Vec::new();
  let mut push = |t: &str, look: Look| match out.last_mut() {
    Some((last, l)) if *l == look => last.push_str(t),
    _ if t.is_empty() => {}
    _ => out.push((t.to_string(), look)),
  };
  let mut look = Look::Text;
  let mut rest = s;
  while let Some(c) = rest.chars().next() {
    if c == '`' {
      let ticks = rest.chars().take_while(|c| *c == '`').count();
      let mark = &rest[..ticks];
      if let Some(end) = rest[ticks..].find(mark) {
        let code = &rest[ticks..ticks + end];
        let code = if ticks > 1 { code.trim() } else { code };
        push(&code.replace("\\|", "|"), Look::Code);
        rest = &rest[ticks + end + ticks..];
        continue;
      }
    }
    if let Some(r) = rest.strip_prefix("**") {
      look = if look == Look::Strong {
        Look::Text
      } else {
        Look::Strong
      };
      rest = r;
      continue;
    }
    // `*word*`: the stars go; a lone star (`2 * 3`) stays.
    if c == '*'
      && let Some(end) = rest[1..].find('*')
      && end > 0
      && !rest[1..].starts_with(' ')
    {
      push(&rest[1..=end], look);
      rest = &rest[end + 2..];
      continue;
    }
    if c == '['
      && let Some(mid) = rest.find("](")
      && let Some(end) = rest[mid..].find(')')
      && !rest[1..mid].contains('[')
    {
      for (t, l) in inline(&rest[1..mid]) {
        push(&t, if l == Look::Text { look } else { l });
      }
      rest = &rest[mid + end + 1..];
      continue;
    }
    if c == '\\' && rest[1..].starts_with(|c: char| c.is_ascii_punctuation()) {
      push(&rest[1..2], look);
      rest = &rest[2..];
      continue;
    }
    push(&rest[..c.len_utf8()], look);
    rest = &rest[c.len_utf8()..];
  }
  out
}

fn len(line: &[(String, Look)]) -> usize {
  line.iter().map(|(t, _)| t.chars().count()).sum()
}

/// Break pieces into lines of at most `width` characters at spaces; longer words are cut.
fn wrap(pieces: TextLine, width: usize) -> Vec<TextLine> {
  let width = width.max(1);
  let mut lines: Vec<TextLine> = vec![Vec::new()];
  let mut used = 0;
  // The word being collected (it may consist of several pieces) and the space before it.
  let mut word: TextLine = Vec::new();
  let mut space: Option<Look> = None;
  let mut flush = |word: &mut TextLine, space: Option<Look>| {
    let n = len(word);
    if n == 0 {
      return;
    }
    if used > 0 && used + 1 + n > width {
      lines.push(Vec::new());
      used = 0;
    } else if used > 0
      && let Some(look) = space
    {
      lines.last_mut().expect("a line").push((" ".into(), look));
      used += 1;
    }
    for (t, look) in word.drain(..) {
      for c in t.chars() {
        if used == width {
          lines.push(Vec::new());
          used = 0;
        }
        let line = lines.last_mut().expect("a line");
        match line.last_mut() {
          Some((last, l)) if *l == look => last.push(c),
          _ => line.push((c.to_string(), look)),
        }
        used += 1;
      }
    }
  };
  for (t, look) in pieces {
    for c in t.chars() {
      if c == ' ' {
        flush(&mut word, space);
        // Inside code the space keeps the look of the code.
        space = Some(look);
        continue;
      }
      match word.last_mut() {
        Some((last, l)) if *l == look => last.push(c),
        _ => word.push((c.to_string(), look)),
      }
    }
  }
  flush(&mut word, space);
  lines
}

/// Cells of a table row; `\|` is a character of a cell.
fn cells(row: &str) -> Vec<TextLine> {
  let row = row.trim().trim_start_matches('|');
  let mut out = vec![String::new()];
  let mut before = ' ';
  for c in row.chars() {
    if c == '|' && before != '\\' {
      out.push(String::new());
    } else {
      out.last_mut().expect("a cell").push(c);
    }
    before = c;
  }
  // The text after the closing bar.
  out.pop();
  out.iter().map(|c| inline(c.trim())).collect()
}

fn table(rows: &[&str], width: usize) -> Vec<TextLine> {
  const GAP: usize = 2;
  let rows: Vec<Vec<TextLine>> = rows
    .iter()
    .enumerate()
    .filter(|(i, _)| *i != 1)
    .map(|(_, r)| cells(r))
    .collect();
  let n = rows.iter().map(Vec::len).max().unwrap_or(0);
  let mut widths: Vec<usize> = (0..n)
    .map(|c| rows.iter().filter_map(|r| r.get(c)).map(|c| len(c)).max())
    .map(|w| w.unwrap_or(0))
    .collect();
  // Too wide: the widest columns give way.
  let room = width.saturating_sub(GAP * n.saturating_sub(1));
  while widths.iter().sum::<usize>() > room {
    let widest = widths.iter_mut().max().expect("a column");
    if *widest <= 4 {
      break;
    }
    *widest -= 1;
  }
  let mut out = Vec::new();
  for (r, row) in rows.into_iter().enumerate() {
    let columns: Vec<Vec<TextLine>> = row
      .into_iter()
      .zip(&widths)
      .map(|(cell, w)| wrap(cell, *w))
      .collect();
    let height = columns.iter().map(Vec::len).max().unwrap_or(0);
    for y in 0..height {
      let mut line: TextLine = Vec::new();
      let mut pad = 0;
      for (cell, w) in columns.iter().zip(&widths) {
        if pad > 0 {
          line.push((" ".repeat(pad), Look::Text));
        }
        let part = cell.get(y).cloned().unwrap_or_default();
        pad = w.saturating_sub(len(&part)) + GAP;
        // The header row in bold.
        line.extend(part.into_iter().map(|(t, look)| match look {
          Look::Text if r == 0 => (t, Look::Strong),
          _ => (t, look),
        }));
      }
      out.push(line);
    }
  }
  out
}

/// The text of a topic for `width` columns: its title, then paragraphs, lists, tables and code.
pub fn layout(topic: &Topic, width: usize) -> Vec<TextLine> {
  let mut out = wrap(vec![(topic.title.clone(), Look::Heading)], width);
  out.push(Vec::new());
  let lines: Vec<&str> = topic.body.lines().collect();
  let is_item = |l: &str| {
    let l = l.trim_start();
    let digits = l.chars().take_while(char::is_ascii_digit).count();
    if l.starts_with("- ") {
      Some(2)
    } else {
      (digits > 0 && l[digits..].starts_with(". ")).then_some(digits + 2)
    }
  };
  let mut i = 0;
  while i < lines.len() {
    let l = lines[i];
    let indent = l.len() - l.trim_start().len();
    if l.trim().is_empty() {
      if out.last().is_some_and(|l| !l.is_empty()) {
        out.push(Vec::new());
      }
      i += 1;
    } else if l.trim_start().starts_with("```") {
      i += 1;
      while i < lines.len() && !lines[i].trim_start().starts_with("```") {
        // Code is not wrapped at spaces: longer lines are cut into pieces.
        let code: Vec<char> = lines[i].chars().collect();
        for part in code.chunks(width.saturating_sub(2).max(1)) {
          out.push(vec![
            ("  ".into(), Look::Text),
            (part.iter().collect(), Look::Code),
          ]);
        }
        if code.is_empty() {
          out.push(Vec::new());
        }
        i += 1;
      }
      i += 1;
    } else if l.starts_with('|') {
      let start = i;
      while i < lines.len() && lines[i].starts_with('|') {
        i += 1;
      }
      out.extend(table(&lines[start..i], width));
    } else if l.starts_with('#') {
      let title = l.trim_start_matches('#').trim();
      let pieces = inline(title)
        .into_iter()
        .map(|(t, _)| (t, Look::Heading))
        .collect();
      out.extend(wrap(pieces, width));
      i += 1;
    } else {
      // A paragraph or list item with its following lines.
      let marker = is_item(l).unwrap_or(0);
      let mut text = l.trim()[marker..].to_string();
      i += 1;
      while i < lines.len() {
        let next = lines[i].trim();
        if next.is_empty() || next.starts_with(['#', '|', '`']) && next.starts_with("```") {
          break;
        }
        if next.starts_with('|') || is_item(lines[i]).is_some() {
          break;
        }
        text.push(' ');
        text.push_str(next);
        i += 1;
      }
      let first = match marker {
        0 => String::new(),
        2 if l.trim().starts_with('-') => "• ".into(),
        n => l.trim()[..n].to_string(),
      };
      let left = indent + first.chars().count();
      let body = wrap(inline(&text), width.saturating_sub(left));
      for (k, part) in body.into_iter().enumerate() {
        let start = if k == 0 {
          format!("{}{first}", " ".repeat(indent))
        } else {
          " ".repeat(left)
        };
        let mut line: TextLine = Vec::new();
        if !start.is_empty() {
          line.push((start, Look::Text));
        }
        line.extend(part);
        out.push(line);
      }
    }
  }
  while out.last().is_some_and(|l| l.is_empty()) {
    out.pop();
  }
  out
}

/// The help window: what is searched, the matches and what is shown of the chosen one.
#[derive(Default)]
pub struct HelpView {
  pub query: String,
  pub hits: Vec<usize>,
  pub selected: usize,
  /// First line shown of the text.
  pub scroll: usize,
  /// The text takes the whole window.
  pub reading: bool,
  /// Height of the text part and number of its lines, set when it is drawn.
  pub page: usize,
  pub lines: usize,
}

impl HelpView {
  pub fn new(query: &str) -> Self {
    let mut v = Self {
      query: query.to_string(),
      ..Self::default()
    };
    v.find();
    v
  }

  fn find(&mut self) {
    self.hits = search(&self.query);
    self.selected = 0;
    self.scroll = 0;
    self.reading = false;
  }

  pub fn topic(&self) -> Option<&'static Topic> {
    topics().get(*self.hits.get(self.selected)?)
  }

  pub fn type_char(&mut self, c: char) {
    self.query.push(c);
    self.find();
  }

  pub fn delete(&mut self) {
    self.query.pop();
    self.find();
  }

  /// Another match (stops at the ends of the list).
  pub fn select(&mut self, step: isize) {
    let last = self.hits.len().saturating_sub(1);
    self.selected = self.selected.saturating_add_signed(step).min(last);
    self.scroll = 0;
  }

  pub fn scroll_by(&mut self, step: isize) {
    let last = self.lines.saturating_sub(self.page);
    self.scroll = self.scroll.saturating_add_signed(step).min(last);
  }

  pub fn scroll_page(&mut self, step: isize) {
    self.scroll_by(step * self.page.saturating_sub(1).max(1) as isize);
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn titles(q: &str) -> Vec<&'static str> {
    search(q)
      .into_iter()
      .map(|i| topics()[i].title.as_str())
      .collect()
  }

  /// Every page of `doc/` is in the help, in the order of the contents.
  #[test]
  fn all_pages_are_included() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("doc");
    let mut found: Vec<String> = std::fs::read_dir(&dir)
      .unwrap()
      .map(|e| e.unwrap().file_name().into_string().unwrap())
      .filter_map(|n| n.strip_suffix(".md").map(str::to_string))
      .filter(|n| n != "README")
      .collect();
    found.sort();
    let mut pages: Vec<&str> = PAGES.iter().map(|p| p.0).collect();
    let readme = std::fs::read_to_string(dir.join("README.md")).unwrap();
    let at = |p: &str| readme.find(&format!("]({p}.md):"));
    assert!(pages.is_sorted_by_key(|p| at(p).expect("in the contents")));
    pages.sort();
    assert_eq!(found, pages);
  }

  #[test]
  fn finds_names_first() {
    for (q, first) in [
      ("round", "ROUND"),
      ("=SUM(", "SUM"),
      (":go_to", "go_to"),
      ("go to", "go_to"),
      ("sort-desc", "sort_descending"),
      ("stdev.s", "STDEV.S, STDEV"),
      ("autofilter", "AutoFilter"),
      ("pivot tables", "Pivot tables"),
      ("getting started", "Getting started"),
    ] {
      assert!(
        titles(q)[0].contains(first),
        "{q}: {:?}",
        titles(q).iter().take(3).collect::<Vec<_>>()
      );
    }
    let all = search("");
    assert_eq!(all, (0..topics().len()).collect::<Vec<_>>());
    assert!(titles("xqzjwv").is_empty());
  }

  #[test]
  fn finds_fuzzily() {
    // Swapped, missing, wrong and left out letters; words of the text.
    for (q, wanted) in [
      ("vlokup", "VLOOKUP"),
      ("slover", "Solver"),
      ("conditonal formating", "Conditional formatting"),
      (
        "slctdwn",
        "select_left, select_right, select_up, select_down",
      ),
      ("frz pns", "freeze_panes"),
      ("standard deviation", "STDEV.S, STDEV"),
      ("ctrl+pagedown", "next_sheet, prev_sheet"),
    ] {
      let t = titles(q);
      let shown = &t[..t.len().min(12)];
      assert!(shown.contains(&wanted), "{q}: {shown:?}");
    }
    assert_eq!(titles("srtdsc")[0], "sort_descending");
    // All words must fit.
    let both = titles("sort descending");
    assert_eq!(both[0], "sort_descending");
    assert!(!both.contains(&"SIN"));
  }

  #[test]
  fn every_topic_has_text() {
    for t in topics() {
      assert!(!t.body.is_empty(), "{}", t.title);
    }
    let start = &topics()[0];
    assert_eq!(start.title, "Getting started");
    assert!(start.body.contains("- First steps"), "{}", start.body);
  }

  #[test]
  fn text_is_laid_out() {
    let show = |l: &TextLine| l.iter().map(|(t, _)| t.as_str()).collect::<String>();
    let t = Topic {
      title: "Title".into(),
      kind: String::new(),
      body: "One **two** [three `x`](a.md#b) 2 * 3 a\\|b\nfour.\n\n- item one\n  goes on\n- `a b`\n\n| | K |\n|---|---|\n| `x \\| y` | long cell text |\n\n```\n# code  here\n```".into(),
      name: String::new(),
      text: String::new(),
    };
    let lines = layout(&t, 18);
    let text: Vec<String> = lines
      .iter()
      .map(|l| show(l).trim_end().to_string())
      .collect();
    assert_eq!(
      text,
      [
        "Title",
        "",
        "One two three x 2",
        "* 3 a|b four.",
        "",
        "• item one goes on",
        "• a b",
        "",
        "       K",
        "x | y  long cell",
        "       text",
        "",
        "  # code  here"
      ]
    );
    assert_eq!(lines[2][2], ("two".to_string(), Look::Strong));
    // Every topic fits any width and shows no Markdown marks of links or bold text.
    for t in topics() {
      for width in [20, 47, 100] {
        for l in layout(t, width) {
          let s = show(&l);
          let table = s.contains("  ");
          assert!(
            table || s.chars().count() <= width,
            "{} {width}: {s}",
            t.title
          );
          let plain: String = l
            .iter()
            .filter(|(_, look)| *look != Look::Code)
            .map(|(t, _)| t.as_str())
            .collect();
          assert!(
            !plain.contains("](") && !plain.contains("**"),
            "{}: {s}",
            t.title
          );
        }
      }
    }
  }
}
