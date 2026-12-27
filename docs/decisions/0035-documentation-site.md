---
status: accepted
date: 2026-12-28
decision-makers: ["@DuhItzAniket"]
consulted: ["coordinator agent (Claude Code), under the owner's delegation of ADR approvals"]
---

# 0035 · The documentation site is built by `cargo xtask docs-site`

## Context and problem statement

C06-T05 asks for a documentation site with tutorials, how-to guides, reference and explanation. It must pass axe and keyboard checks (A11Y-05, A11Y-25) and make no request to any other place (ADR-0012). The Python API needs a generated reference (OD-11). Which generator builds the pages?

## Decision drivers

* Blind and low-vision people who use a screen reader are a primary audience, of the documentation too.
* No request leaves the site: no web fonts, trackers or scripts from elsewhere.
* Licences on our list only (AGENTS.md rule 8).
* Little to maintain: one maintainer, and a tool that lasts longer than v1.0.
* The reference is already generated from code; the site should take it as it is.

## Considered options

* **A. A small builder of our own in `xtask`, on the Markdown parser `pulldown-cmark`**
* B. mdBook
* C. Material for MkDocs, or its successor Zensical
* D. Astro Starlight
* E. Sphinx with MyST and the PyData theme
* For the Python API: a script with Python's own `ast` module, pdoc, or Sphinx

## Decision outcome

Chosen option: **A**, and for the Python API the **`ast` script**. Every ready-made generator had a problem of accessibility, licence or maintenance (below), and the pages we need are simple.

* `cargo xtask docs-site` turns the pages listed in `docs/site/site.json` into plain HTML in `target/docs-site`. A page needs no script. It has a skip link, landmarks, one first-level heading, the way to every other page and, where it is long, its own contents. Colours and fonts are the app's (`packages/ui`), so light, dark, high contrast and forced colours follow the system.
* **Raw HTML in a page is refused**, not escaped: the build stops and names the file and line. Escaped, it would show as broken text, and nobody would notice before a reader does. HTML comments are refused too. Images are refused until the builder can demand a text for each. A link may lead to a web or mail address, to a page of the site, or to a file in the repository, which becomes a link to GitHub. Any other address, such as `javascript:`, a missing file and a missing heading stop the build. So no page can bring in a script. Each page also carries a Content-Security-Policy that allows styles and fonts from the site itself and nothing else.
* Diagrams (Mermaid) need a script to draw, so the page links to the one on GitHub instead.
* `.github/scripts/reference_docs.py` writes the Python reference from the package's docstrings, and the spec reference from the newest JSON Schema. The CLI crate writes the command reference from its own definitions. The pages are committed, and tests fail when one is out of date.
* `pulldown-cmark` (MIT) is a dependency of `xtask` only and ships in nothing. It brings in `pulldown-cmark-escape` (MIT) and `unicase` (MIT OR Apache-2.0).
* **The limit:** if the builder grows past about 800 lines, or needs a second new dependency, a ready-made tool is the better answer, and this decision is looked at again.

### Consequences

* Good, because accessibility is ours to decide and to test, down to each element.
* Good, because there is no script to review, block or keep up to date.
* Bad, because there is no search. The page "All pages" lists every page and its main headings instead.
* Bad, because versions, translations and syntax colours would be work of our own.

### Confirmation

Unit tests of the builder; `docs-site.yml`, which builds the site and tests it in Chromium: axe on every page and in four themes, the keyboard, no sideways scrolling at 320 pixels, and no request to another place. A person has not yet read the site with a screen reader.

## Pros and cons of the options

As they were on 2026-12-27.

### A. Our own builder

* Good, because it adds one small parser that rustdoc uses too.
* Bad, because we maintain it.

### B. mdBook 0.5.4 (MPL-2.0)

* Good, because it is one Rust program and loads its own fonts.
* Bad, because S, `/` and `?` work as single keys with no setting to turn them off, which WCAG 2.1.4 (level A) asks for. S and `/` go only if search goes. Speech input can set such keys off by accident, and they clash with a screen reader's own.
* Bad, because the left and right arrow keys change the page.
* Bad, because there is no skip link. Mending these means replacing its template and scripts, and following each of its releases.

### C. Material for MkDocs 9.8.3 (MIT) and Zensical 0.1.8 (MIT)

* Good, because Material has search and, through a plugin, Python API pages.
* Bad, because Material reaches the end of its life on 2027-05-05, and Zensical is a beta with a release almost every week.
* Bad, because Material loads Google Fonts unless told not to. We found no accessibility statement for either.

### D. Astro Starlight 0.43.4 (MIT)

* Good, because accessibility is one of its stated aims.
* Bad, because Astro brings `sharp` with libvips (LGPL-3.0) as an optional package, which we would have to block, and a large npm tree.

### E. Sphinx 9.2 (BSD-2-Clause) with MyST (MIT) and the PyData theme (BSD-3-Clause)

* Good, because the PyData theme documents its accessibility work and audits, the best of the five.
* Bad, because docutils also contains files under the GPL, and Sphinx 9.2 needs Python 3.13.

### The Python API

* The `ast` script reads the source, so nothing is imported or compiled. All 39 public names of the package have a docstring, and a name without one stops it.
* pdoc 16 (MIT-0) is not on our licence list, and its pages would look and work differently from the rest.

## More information

[C06-T05](../planning/implementation-plan.md), OD-11 (closed with this decision) and OD-13 (open: GitHub Pages and a domain are the owner's) in [open decisions](../planning/open-decisions.md). Look at this again when the site needs search, versions or translations.
