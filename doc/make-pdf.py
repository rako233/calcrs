#!/usr/bin/env python3
"""Build doc/calcrs-manual.pdf from the Markdown files in this folder.

The Markdown files are the source: never edit the PDF, change them and run this again
(from anywhere): `python3 doc/make-pdf.py [output.pdf]`.

Needs `pandoc` and `weasyprint`. README.md gives the introduction and, with the links of
its "Contents" list, the chapters and their order.
"""

import html
import re
import subprocess
import sys
from pathlib import Path

DOC = Path(__file__).resolve().parent
ROOT = DOC.parent
REPO = "https://github.com/rako233/calcrs/blob/main/"

CSS = """
@font-face { font-family: Symbols; src: url("assets/fonts/DejaVuSans.ttf"); }
@page {
  size: A4; margin: 22mm 20mm 20mm;
  @top-left { content: string(chapter); font: 8pt "Liberation Sans", Symbols; color: #666; }
  @bottom-right { content: counter(page); font: 8pt "Liberation Sans", Symbols; color: #666; }
}
@page cover { @top-left { content: none } @bottom-right { content: none } }
@page contents { @top-left { content: none } }
body { font: 10pt/1.45 "Liberation Sans", Symbols, sans-serif; color: #1a1a1a; }
.cover { page: cover; padding-top: 80mm; }
.cover h1 { font-size: 40pt; margin: 0; color: #1f3a5f; string-set: none; }
.cover p { font-size: 14pt; color: #555; margin: 3mm 0; }
.contents { page: contents; break-before: page; }
.contents ol, .contents ul { list-style: none; margin: 0; padding: 0; }
.contents > ol > li { margin-top: 2.2mm; font-weight: bold; break-inside: avoid; }
.contents ul li { font-weight: normal; font-size: 9pt; padding-left: 6mm; line-height: 1.4; }
.contents a { color: inherit; }
.contents a::after { content: leader(" . ") target-counter(attr(href), page); color: #666; }
section { break-before: page; }
h1 { string-set: chapter content(); font-size: 22pt; line-height: 1.2; margin: 0 0 6mm; }
h1, h2, h3, h4 { color: #1f3a5f; break-after: avoid; }
h2 { font-size: 14pt; margin: 8mm 0 2.5mm; border-bottom: .5pt solid #c5cfdb; }
h3 { font-size: 11.5pt; margin: 6mm 0 2mm; }
.entry { break-inside: avoid; }
.entry ul, .entry pre { margin-bottom: 1.5mm; }
.entry p { margin-bottom: 1mm; }
h4 { font-size: 10pt; margin: 4mm 0 1mm; }
p { margin: 0 0 2.5mm; orphans: 2; widows: 2; }
ul, ol { margin: 0 0 2.5mm; padding-left: 6mm; }
li { margin-bottom: .8mm; }
a { color: #1a5fa8; text-decoration: none; }
code { font: .88em "DejaVu Sans Mono", "Liberation Mono", Symbols, monospace;
  background: #f1f3f5; border-radius: 2pt; padding: 0 1.5pt; overflow-wrap: break-word; }
code.short { white-space: nowrap; }
pre { background: #f6f7f9; border: .5pt solid #dde1e6; border-radius: 3pt; padding: 2.5mm 3mm;
  margin: 0 0 3mm; white-space: pre-wrap; break-inside: avoid; line-height: 1.35; }
pre code { background: none; padding: 0; font-size: 7.8pt; }
table { border-collapse: collapse; width: 100%; margin: 0 0 4mm; font-size: 9pt; }
thead { display: table-header-group; }
tr { break-inside: avoid; }
th { background: #e8edf3; text-align: left; }
th, td { border: .5pt solid #c9d0d8; padding: 1.1mm 2mm; vertical-align: top; }
"""


def pandoc(text: str, prefix: str) -> str:
    """GitHub Markdown as HTML, every id starting with `prefix`."""
    cmd = ["pandoc", "-f", "gfm", "-t", "html5", "--no-highlight", "--wrap=none"]
    cmd.append(f"--id-prefix={prefix}--")
    out = subprocess.run(cmd, input=text, capture_output=True, text=True, check=True).stdout
    # Pandoc asks for the text form of some arrows with an invisible character.
    out = out.replace("\ufe0e", "")
    # Short code such as `<leader> n d` stays on one line.
    short = r"(?<!<pre>)<code>((?:&\w+;|[^<&]){1,16})</code>"
    return re.sub(short, r'<code class="short">\1</code>', out)


def fix_links(body: str, stem: str, chapters: list[str]) -> str:
    """Links between the files become links inside the PDF, other files go to GitHub."""

    def one(m: re.Match) -> str:
        url = html.unescape(m[1])
        if re.match(r"[a-z]+:", url):
            return m[0]
        file, _, anchor = url.partition("#")
        if not file:
            anchor = anchor.removeprefix(f"{stem}--")
            new = f"#{stem}--{anchor}"
        elif file.removesuffix(".md") in chapters:
            target = file.removesuffix(".md")
            new = f"#{target}--{anchor}" if anchor else f"#{target}"
        else:
            path = (DOC / file).resolve()
            if not path.exists():
                sys.exit(f"{stem}.md: link to a missing file: {url}")
            new = REPO + path.relative_to(ROOT).as_posix() + (f"#{anchor}" if anchor else "")
        return f'href="{html.escape(new)}"'

    return re.sub(r'href="([^"]*)"', one, body)


def main() -> None:
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else DOC / "calcrs-manual.pdf"
    readme = (DOC / "README.md").read_text(encoding="utf-8")
    contents = re.search(r"^## Contents\n(.*?)(?=^## )", readme, re.M | re.S)
    if not contents:
        sys.exit("README.md: no section 'Contents'")
    names = re.findall(r"^\d+\. \[[^]]*\]\(([\w-]+)\.md\)", contents[1], re.M)
    missing = {p.stem for p in DOC.glob("*.md")} - {"README", *names}
    if missing:
        sys.exit(f"not in the contents of README.md: {', '.join(sorted(missing))}")

    # The numbered list is replaced by the table of contents; what follows it stays.
    after = re.split(r"\n\n(?=\S)", contents[1].strip())[1:]
    intro = readme[: contents.start()] + "\n\n".join(after) + "\n\n" + readme[contents.end() :]
    intro = re.sub(r"^# .*", "# Introduction", intro, count=1)

    chapters = ["README", *names]
    body, toc = [], []
    for stem in chapters:
        text = intro if stem == "README" else (DOC / f"{stem}.md").read_text(encoding="utf-8")
        part = fix_links(pandoc(text, stem), stem, chapters)
        if stem in ("functions", "commands"):
            # Each function or command stays on one page.
            entry = r"(<h3 .*?)(?=<h[23] |\Z)"
            part = re.sub(entry, r'<div class="entry">\1</div>\n', part, flags=re.S)
        body.append(f'<section id="{stem}">\n{part}</section>')
        heads = re.findall(r'<h([12]) id="([^"]*)">(.*?)</h\1>', part, re.S)
        title = next(t for level, _, t in heads if level == "1")
        subs = "".join(f'<li><a href="#{i}">{t}</a></li>' for n, i, t in heads if n == "2")
        toc.append(f'<li><a href="#{stem}">{title}</a><ul>{subs}</ul></li>')

    pages = "\n".join(body)
    ids = set(re.findall(r'\bid="([^"]*)"', pages))
    broken = sorted(set(re.findall(r'href="#([^"]*)"', pages)) - ids)
    if broken:
        sys.exit("links to missing headings: " + ", ".join(broken))

    cargo = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    version = re.search(r'^version = "(.*)"', cargo, re.M)[1]
    page = f"""<!DOCTYPE html><html lang="en"><head><meta charset="utf-8">
<title>calcrs manual</title><style>{CSS}</style></head><body>
<div class="cover"><h1>calcrs</h1><p>A spreadsheet for the Linux terminal</p>
<p>User manual, version {version}</p></div>
<nav class="contents"><h2>Contents</h2><ol>{"".join(toc)}</ol></nav>
{pages}</body></html>"""
    cmd = ["weasyprint", "--base-url", f"{ROOT}/", "-", str(out)]
    subprocess.run(cmd, input=page, text=True, check=True)
    print(f"{out}: {len(chapters)} chapters")


if __name__ == "__main__":
    main()
