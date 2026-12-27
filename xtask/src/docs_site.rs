// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `cargo xtask docs-site`: builds the documentation site from the repository's Markdown into
//! `target/docs-site` (ADR-0035). `docs/site/site.json` lists the pages.
//!
//! The pages are plain HTML that needs no script, with a skip link, landmarks and one `h1`
//! each. A page is refused when it holds raw HTML, an image, a link to an address that is
//! not a web or mail address, or a link to a file, page or heading that is not there. So no
//! page can bring in a script. A Content-Security-Policy in every page says the same to the
//! browser: styles and fonts from the site itself, and nothing else.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Context as _, Result, bail};
use pulldown_cmark::{CodeBlockKind, Event, LinkType, Options, Parser, Tag, TagEnd, html};
use serde::Deserialize;

/// The list of pages, relative to the workspace root.
const CONFIG: &str = "docs/site/site.json";

/// Where the site is written, relative to the workspace root.
const OUTPUT: &str = "target/docs-site";

/// Where links to files that are not on the site go.
const REPOSITORY: &str = "https://github.com/DuhItzAniket/SONARITHM";

/// The page of all pages and their headings.
const ALL_PAGES: &str = "all-pages.html";

/// What a page may load: its styles and fonts, from the site itself.
const POLICY: &str = "default-src 'none'; style-src 'self'; font-src 'self'; \
                      base-uri 'none'; form-action 'none'";

/// Files copied to the site: where from, and the name there.
const FILES: [(&str, &str); 2] = [
    ("docs/site/site.css", "assets/site.css"),
    ("packages/ui/src/generated/tokens.css", "assets/tokens.css"),
];

/// The app's fonts, and their stylesheet, which names them by this path.
const FONTS: &str = "packages/ui/fonts";
const FONT_STYLES: &str = "packages/ui/src/generated/fonts.css";
const FONT_PATH: &str = "../../fonts/";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Site {
    home: String,
    groups: Vec<Group>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    title: String,
    pages: Vec<Entry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    source: String,
    summary: String,
}

/// A heading: its level, `id` and text.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Heading {
    level: usize,
    id: String,
    text: String,
}

/// A Markdown file as HTML.
#[derive(Debug, Default)]
struct Page {
    title: String,
    /// The HTML after the `h1`.
    body: String,
    headings: Vec<Heading>,
    /// Links to headings on the site: the page's address, and the heading's `id`.
    wanted: BTreeSet<(String, String)>,
}

/// Builds the site and writes it.
pub(crate) fn run(root: &Path) -> Result<()> {
    let pages = build(root)?;
    let out = root.join(OUTPUT);
    if out.exists() {
        std::fs::remove_dir_all(&out).with_context(|| format!("removing {}", out.display()))?;
    }
    let write = |name: &str, content: &[u8]| -> Result<()> {
        let path = out.join(name);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        std::fs::write(&path, content).with_context(|| format!("writing {}", path.display()))
    };
    for (address, page) in &pages {
        write(address, page.as_bytes())?;
    }
    for (from, to) in FILES {
        write(to, read(root, from)?.as_bytes())?;
    }
    let styles = read(root, FONT_STYLES)?.replace(FONT_PATH, "fonts/");
    write("assets/fonts.css", styles.as_bytes())?;
    for file in std::fs::read_dir(root.join(FONTS)).context(FONTS)? {
        let path = file?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.ends_with(".woff2") || name == "LICENSE.txt" {
            let content = std::fs::read(&path).with_context(|| path.display().to_string())?;
            write(&format!("assets/fonts/{name}"), &content)?;
        }
    }
    println!("docs-site: {} pages -> {OUTPUT}", pages.len());
    Ok(())
}

fn read(root: &Path, name: &str) -> Result<String> {
    std::fs::read_to_string(root.join(name)).with_context(|| format!("reading {name}"))
}

/// Every page of the site by its address.
fn build(root: &Path) -> Result<BTreeMap<String, String>> {
    let site: Site = serde_json::from_str(&read(root, CONFIG)?).context(CONFIG)?;
    let entries = || site.groups.iter().flat_map(|group| &group.pages);
    let mut addresses = BTreeMap::from([(site.home.clone(), "index.html".to_owned())]);
    for entry in entries() {
        let address = address(&entry.source)?;
        if addresses.insert(entry.source.clone(), address).is_some() {
            bail!("{CONFIG}: {} is listed twice", entry.source);
        }
    }
    let mut pages = BTreeMap::new();
    for source in addresses.keys() {
        let links = Links {
            root,
            source,
            addresses: &addresses,
        };
        pages.insert(source.as_str(), render(&read(root, source)?, &links)?);
    }
    check_headings(&pages, &addresses)?;

    let mut out = BTreeMap::new();
    let order: Vec<&str> = std::iter::once(site.home.as_str())
        .chain(entries().map(|entry| entry.source.as_str()))
        .collect();
    for (place, source) in order.iter().enumerate() {
        let (Some(page), Some(address)) = (pages.get(source), addresses.get(*source)) else {
            continue;
        };
        let mut body = contents(page);
        body.push_str(&page.body);
        if place == 0 {
            body.push_str(&overview(&site, &pages, &addresses));
        }
        let beside = |place: Option<usize>| {
            let source = order.get(place?)?;
            Some((addresses.get(*source)?, &pages.get(source)?.title))
        };
        body.push_str(&neighbours(
            address,
            beside(place.checked_sub(1)),
            beside(Some(place + 1)),
        ));
        let nav = navigation(&site, &pages, &addresses, address);
        let html = shell(address, &page.title, &nav, &body, Some(source));
        out.insert(address.clone(), html);
    }
    let nav = navigation(&site, &pages, &addresses, ALL_PAGES);
    let body = all_pages(&order, &pages, &addresses);
    let html = shell(ALL_PAGES, "All pages", &nav, &body, None);
    out.insert(ALL_PAGES.to_owned(), html);
    Ok(out)
}

/// `docs/tutorials/quickstart.md` is at `tutorials/quickstart.html`.
fn address(source: &str) -> Result<String> {
    source
        .strip_prefix("docs/")
        .and_then(|path| path.strip_suffix(".md"))
        .map(|path| format!("{path}.html"))
        .with_context(|| format!("{CONFIG}: {source} is not a Markdown file under docs/"))
}

/// The way from the page at `from` to `to`, both addresses on the site.
fn relative(from: &str, to: &str) -> String {
    format!("{}{to}", "../".repeat(from.matches('/').count()))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A heading's `id`, as GitHub makes it, so that the same links work there and here.
fn slug(text: &str, taken: &[Heading]) -> String {
    let plain: String = text
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect();
    let free = |id: &str| taken.iter().all(|heading| heading.id != id);
    if free(&plain) {
        return plain;
    }
    // One of these is free: there are no more headings than numbers.
    (1..=taken.len())
        .map(|n| format!("{plain}-{n}"))
        .find(|id| free(id))
        .unwrap_or(plain)
}

/// What a link in one file leads to.
struct Links<'a> {
    root: &'a Path,
    source: &'a str,
    addresses: &'a BTreeMap<String, String>,
}

impl Links<'_> {
    /// The link's address on the site, with the page and heading it wants there.
    fn resolve(&self, to: &str) -> Result<(String, Option<(String, String)>)> {
        let here = self.addresses.get(self.source).context("not a page")?;
        if let Some(id) = to.strip_prefix('#') {
            return Ok((to.to_owned(), Some((here.clone(), id.to_owned()))));
        }
        let before_path = to.split(['/', '#', '?']).next().unwrap_or_default();
        if let Some((scheme, _)) = before_path.split_once(':') {
            return match scheme.to_ascii_lowercase().as_str() {
                "https" | "http" | "mailto" => Ok((to.to_owned(), None)),
                _ => bail!("a link to `{to}`: only web and mail addresses are allowed"),
            };
        }
        let (path, id) = to.split_once('#').unwrap_or((to, ""));
        let mut parts: Vec<&str> = self.source.split('/').collect();
        parts.pop();
        for part in path.split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    parts
                        .pop()
                        .with_context(|| format!("a link out of the repository: `{to}`"))?;
                }
                part => parts.push(part),
            }
        }
        let file = parts.join("/");
        let fragment = if id.is_empty() {
            String::new()
        } else {
            format!("#{id}")
        };
        if path.starts_with('/') {
            bail!("a link to `{to}`: name files by the way from this one");
        }
        if let Some(address) = self.addresses.get(&file) {
            let wanted = (!id.is_empty()).then(|| (address.clone(), id.to_owned()));
            return Ok((format!("{}{fragment}", relative(here, address)), wanted));
        }
        let target = self.root.join(&file);
        if !target.exists() {
            bail!("a link to `{to}`, which does not exist");
        }
        let kind = if target.is_dir() { "tree" } else { "blob" };
        Ok((format!("{REPOSITORY}/{kind}/main/{file}{fragment}"), None))
    }
}

/// Refuses what a page may not hold, and gives a link its address on the site.
fn admit<'a>(
    event: Event<'a>,
    links: &Links<'_>,
    wanted: &mut BTreeSet<(String, String)>,
) -> Result<Event<'a>> {
    match event {
        Event::Html(_) | Event::InlineHtml(_) | Event::Start(Tag::HtmlBlock) => {
            bail!("raw HTML is not allowed on the site")
        }
        Event::Start(Tag::Image { .. }) => bail!("images are not supported on the site yet"),
        Event::Start(Tag::Link {
            link_type,
            dest_url,
            title,
            id,
        }) if link_type != LinkType::Email => {
            let (to, heading) = links.resolve(&dest_url)?;
            wanted.extend(heading);
            Ok(Event::Start(Tag::Link {
                link_type,
                dest_url: to.into(),
                title,
                id,
            }))
        }
        event => Ok(event),
    }
}

/// Turns one Markdown file into a page.
fn render(markdown: &str, links: &Links<'_>) -> Result<Page> {
    let mut page = Page::default();
    let mut events: Vec<Event<'_>> = Vec::new();
    let mut heading: Option<(usize, String)> = None;
    let mut table: Option<Table<'_>> = None;
    let mut tables = 0;
    let mut diagram = false;
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    for (event, range) in Parser::new_ext(markdown, options).into_offset_iter() {
        let line = markdown
            .get(..range.start)
            .map_or(0, |before| before.matches('\n').count() + 1);
        let place = || format!("{}:{line}", links.source);
        if let (Some((_, text)), Event::Text(more) | Event::Code(more)) = (&mut heading, &event) {
            text.push_str(more);
        }
        let event = match admit(event, links, &mut page.wanted).with_context(place)? {
            // A picture made by a script on GitHub; its source is no text to read.
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(language)))
                if &*language == "mermaid" =>
            {
                diagram = true;
                let file = links.source;
                Event::Html(
                    format!(
                        "<p>There is a diagram here. \
                         <a href=\"{REPOSITORY}/blob/main/{file}\">See it on GitHub</a>.</p>\n"
                    )
                    .into(),
                )
            }
            Event::End(TagEnd::CodeBlock) if diagram => {
                diagram = false;
                continue;
            }
            Event::Text(_) if diagram => continue,
            Event::Start(Tag::Heading { level, .. }) => {
                heading = Some((level as usize, String::new()));
                continue;
            }
            Event::End(TagEnd::Heading(_)) => {
                let (level, text) = heading.take().unwrap_or_default();
                if (level == 1) != page.headings.is_empty() {
                    bail!(
                        "{}: a page starts with its only first-level heading",
                        place()
                    );
                }
                let id = slug(&text, &page.headings);
                if level > 1 {
                    let html = format!("<h{level} id=\"{id}\">{}</h{level}>\n", escape(&text));
                    events.push(Event::Html(html.into()));
                }
                page.headings.push(Heading { level, id, text });
                continue;
            }
            // The text of a heading, which is written above.
            _ if heading.is_some() => continue,
            Event::Start(Tag::Table(_)) => {
                table = Some(Table::default());
                continue;
            }
            Event::End(TagEnd::Table) => {
                tables += 1;
                let under = page.headings.last().map_or("", |last| last.text.as_str());
                let html = table.take().unwrap_or_default().html(tables, under);
                Event::Html(html.into())
            }
            event => event,
        };
        if page.headings.is_empty() {
            bail!(
                "{}: a page starts with its only first-level heading",
                place()
            );
        }
        match &mut table {
            Some(table) => table.push(event),
            None => events.push(event),
        }
    }
    page.title = page
        .headings
        .first()
        .map(|first| first.text.clone())
        .with_context(|| format!("{}: no heading", links.source))?;
    html::push_html(&mut page.body, events.into_iter());
    Ok(page)
}

/// A table: its rows of cells, the header first.
#[derive(Default)]
struct Table<'a> {
    rows: Vec<Vec<Vec<Event<'a>>>>,
}

impl<'a> Table<'a> {
    fn push(&mut self, event: Event<'a>) {
        match event {
            Event::Start(Tag::TableHead | Tag::TableRow) => self.rows.push(Vec::new()),
            Event::Start(Tag::TableCell) => {
                if let Some(row) = self.rows.last_mut() {
                    row.push(Vec::new());
                }
            }
            Event::End(TagEnd::TableHead | TagEnd::TableRow | TagEnd::TableCell) => {}
            event => {
                if let Some(cell) = self.rows.last_mut().and_then(|row| row.last_mut()) {
                    cell.push(event);
                }
            }
        }
    }

    /// The table in a box that scrolls sideways and takes the focus, so that the keyboard can
    /// scroll it. Where Markdown's header row is empty, the first column names the rows.
    fn html(self, number: usize, under: &str) -> String {
        let mut rows = self.rows.into_iter().peekable();
        let named_rows = rows
            .next_if(|head| head.iter().all(Vec::is_empty))
            .is_some();
        let label = escape(under);
        let mut out = format!(
            "<div class=\"table\" role=\"group\" aria-label=\"Table {number}: {label}\" \
             tabindex=\"0\"><table>\n"
        );
        for (place, row) in rows.enumerate() {
            out.push_str("<tr>");
            for (column, cell) in row.into_iter().enumerate() {
                let (open, close) = match (named_rows, place, column) {
                    (true, _, 0) => ("<th scope=\"row\">", "</th>"),
                    (false, 0, _) => ("<th scope=\"col\">", "</th>"),
                    _ => ("<td>", "</td>"),
                };
                out.push_str(open);
                html::push_html(&mut out, cell.into_iter());
                out.push_str(close);
            }
            out.push_str("</tr>\n");
        }
        out.push_str("</table></div>\n");
        out
    }
}

/// Every link to a heading leads to one.
fn check_headings(
    pages: &BTreeMap<&str, Page>,
    addresses: &BTreeMap<String, String>,
) -> Result<()> {
    let known: BTreeSet<(&str, &str)> = pages
        .iter()
        .filter_map(|(source, page)| Some((addresses.get(*source)?, page)))
        .flat_map(|(address, page)| {
            let ids = page.headings.iter().map(|heading| heading.id.as_str());
            ids.map(|id| (address.as_str(), id))
        })
        .collect();
    for (source, page) in pages {
        for (address, id) in &page.wanted {
            if !known.contains(&(address.as_str(), id.as_str())) {
                bail!("{source}: a link to the heading `{id}`, which is not on {address}");
            }
        }
    }
    Ok(())
}

/// "On this page": the second-level headings, where there are enough to choose from.
fn contents(page: &Page) -> String {
    let items: Vec<&Heading> = page.headings.iter().filter(|h| h.level == 2).collect();
    if items.len() < 3 {
        return String::new();
    }
    let mut out = "<nav aria-label=\"On this page\">\n<p>On this page</p>\n<ul>\n".to_owned();
    for heading in items {
        let text = escape(&heading.text);
        let _ = writeln!(out, "<li><a href=\"#{}\">{text}</a></li>", heading.id);
    }
    out.push_str("</ul>\n</nav>\n");
    out
}

/// The links to every page, by group; the page at `here` is marked.
fn navigation(
    site: &Site,
    pages: &BTreeMap<&str, Page>,
    addresses: &BTreeMap<String, String>,
    here: &str,
) -> String {
    let item = |address: &str, title: &str| {
        let current = if address == here {
            " aria-current=\"page\""
        } else {
            ""
        };
        let (to, title) = (relative(here, address), escape(title));
        format!("<li><a href=\"{to}\"{current}>{title}</a></li>\n")
    };
    let mut out = "<nav aria-label=\"Documentation\">\n<ul>\n".to_owned();
    out.push_str(&item("index.html", "Home"));
    out.push_str(&item(ALL_PAGES, "All pages"));
    out.push_str("</ul>\n");
    for (number, group) in site.groups.iter().enumerate() {
        let title = escape(&group.title);
        let _ = writeln!(out, "<p id=\"group-{number}\">{title}</p>");
        let _ = writeln!(out, "<ul aria-labelledby=\"group-{number}\">");
        for entry in &group.pages {
            if let (Some(address), Some(page)) = (
                addresses.get(&entry.source),
                pages.get(entry.source.as_str()),
            ) {
                out.push_str(&item(address, &page.title));
            }
        }
        out.push_str("</ul>\n");
    }
    out.push_str("</nav>\n");
    out
}

/// The home page's list of every page with what it is about.
fn overview(
    site: &Site,
    pages: &BTreeMap<&str, Page>,
    addresses: &BTreeMap<String, String>,
) -> String {
    let mut out = String::new();
    for group in &site.groups {
        let _ = writeln!(out, "<h2>{}</h2>\n<ul>", escape(&group.title));
        for entry in &group.pages {
            if let (Some(address), Some(page)) = (
                addresses.get(&entry.source),
                pages.get(entry.source.as_str()),
            ) {
                let (title, summary) = (escape(&page.title), escape(&entry.summary));
                let _ = writeln!(out, "<li><a href=\"{address}\">{title}</a>: {summary}</li>");
            }
        }
        out.push_str("</ul>\n");
    }
    out
}

/// Every page with its second-level headings.
fn all_pages(
    order: &[&str],
    pages: &BTreeMap<&str, Page>,
    addresses: &BTreeMap<String, String>,
) -> String {
    let mut out = String::new();
    for source in order {
        let (Some(page), Some(address)) = (pages.get(source), addresses.get(*source)) else {
            continue;
        };
        let title = escape(&page.title);
        let _ = writeln!(out, "<h2><a href=\"{address}\">{title}</a></h2>");
        let headings: Vec<&Heading> = page.headings.iter().filter(|h| h.level == 2).collect();
        if headings.is_empty() {
            continue;
        }
        out.push_str("<ul>\n");
        for Heading { id, text, .. } in headings {
            let text = escape(text);
            let _ = writeln!(out, "<li><a href=\"{address}#{id}\">{text}</a></li>");
        }
        out.push_str("</ul>\n");
    }
    out
}

/// The links to the pages before and after this one.
fn neighbours(
    here: &str,
    before: Option<(&String, &String)>,
    after: Option<(&String, &String)>,
) -> String {
    let mut out = "<nav aria-label=\"Previous and next page\">\n<ul>\n".to_owned();
    for (word, page) in [("Previous", before), ("Next", after)] {
        if let Some((address, title)) = page {
            let (to, title) = (relative(here, address), escape(title));
            let _ = writeln!(out, "<li>{word}: <a href=\"{to}\">{title}</a></li>");
        }
    }
    out.push_str("</ul>\n</nav>\n");
    out
}

/// A whole page around `body`. `source` is the file it was made from, if there is one.
fn shell(here: &str, title: &str, nav: &str, body: &str, source: Option<&str>) -> String {
    let title = escape(title);
    let window = if here == "index.html" {
        title.clone()
    } else {
        format!("{title} – SONARITHM documentation")
    };
    let assets = relative(here, "assets");
    let home = relative(here, "index.html");
    let origin = source.map_or(String::new(), |source| {
        format!("<p><a href=\"{REPOSITORY}/blob/main/{source}\">This page on GitHub</a></p>\n")
    });
    format!(
        "<!doctype html>\n\
         <html lang=\"en\">\n\
         <head>\n\
         <meta charset=\"utf-8\">\n\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{POLICY}\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{window}</title>\n\
         <link rel=\"stylesheet\" href=\"{assets}/fonts.css\">\n\
         <link rel=\"stylesheet\" href=\"{assets}/tokens.css\">\n\
         <link rel=\"stylesheet\" href=\"{assets}/site.css\">\n\
         </head>\n\
         <body>\n\
         <a class=\"skip\" href=\"#content\">Skip to the content</a>\n\
         <header><p><a href=\"{home}\">SONARITHM documentation</a></p></header>\n\
         <div class=\"columns\">\n\
         {nav}\
         <main id=\"content\" tabindex=\"-1\">\n\
         <h1>{title}</h1>\n\
         {body}\
         </main>\n\
         </div>\n\
         <footer>\n\
         {origin}\
         <p>Text under CC BY 4.0. The fonts are IBM Plex, under the \
         <a href=\"{assets}/fonts/LICENSE.txt\">SIL Open Font License</a>.</p>\n\
         </footer>\n\
         </body>\n\
         </html>\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Renders `markdown` as `docs/how-to/a.md`, beside `docs/how-to/b.md`.
    fn page(markdown: &str) -> Result<Page> {
        let addresses = ["docs/how-to/a.md", "docs/how-to/b.md"]
            .map(|source| (source.to_owned(), address(source).unwrap()))
            .into();
        let root = crate::workspace_root()?;
        let links = Links {
            root: &root,
            source: "docs/how-to/a.md",
            addresses: &addresses,
        };
        render(markdown, &links)
    }

    fn body(markdown: &str) -> String {
        page(&format!("# A\n\n{markdown}")).unwrap().body
    }

    fn refusal(markdown: &str) -> String {
        format!("{:#}", page(&format!("# A\n\n{markdown}")).unwrap_err())
    }

    #[test]
    fn a_page_cannot_bring_in_html_or_a_script() {
        for html in [
            "<script>alert(1)</script>",
            "text <img src=x onerror=alert(1)> text",
            "<!-- a comment -->",
            "| a |\n|---|\n| <b>x</b> |",
            "## <i>x</i>",
        ] {
            assert!(refusal(html).contains("raw HTML"), "{html}");
        }
        assert!(refusal("one\n\n<b>x</b>").starts_with("docs/how-to/a.md:5: raw HTML"));
        for link in [
            "[x](javascript:alert(1))",
            "[x](JavaScript:alert(1))",
            "[x](data:text/html,x)",
            "[x]: vbscript:x\n\n[x]",
        ] {
            assert!(refusal(link).contains("only web and mail"), "{link}");
        }
        assert!(refusal("![x](y.png)").contains("images"));
        // HTML in code and escaped HTML are text.
        assert!(body("`<script>` and \\<b>").contains("<code>&lt;script&gt;</code> and &lt;b&gt;"));
        let quoted = page("# A \"b\" & `<c>`").unwrap();
        let html = shell("a.html", &quoted.title, "", "", None);
        assert!(html.contains("<h1>A &quot;b&quot; &amp; &lt;c&gt;</h1>"));
    }

    #[test]
    fn links_lead_to_the_site_or_to_the_repository() {
        assert!(body("[x](b.md)").contains("href=\"../how-to/b.html\""));
        assert!(body("[x](b.md#c)").contains("href=\"../how-to/b.html#c\""));
        assert!(
            body("[x](../README.md#y)")
                .contains(&format!("{REPOSITORY}/blob/main/docs/README.md#y"))
        );
        assert!(body("[x](../sdlc)").contains(&format!("{REPOSITORY}/tree/main/docs/sdlc")));
        assert!(body("[x](https://example.org/a:b)").contains("href=\"https://example.org/a:b\""));
        assert!(body("<a@example.org>").contains("href=\"mailto:a@example.org\""));
        assert!(refusal("[x](gone.md)").contains("does not exist"));
        assert!(refusal("[x](../../../x.md)").contains("out of the repository"));
        assert!(refusal("[x](/docs/README.md)").contains("way from this one"));
        // The heading is looked up once all pages are there.
        let wanted = page("# A\n\n[x](b.md#c) [y](#d)").unwrap().wanted;
        let places = [("how-to/a.html", "d"), ("how-to/b.html", "c")];
        assert_eq!(
            wanted,
            places.map(|(a, b)| (a.to_owned(), b.to_owned())).into()
        );
    }

    #[test]
    fn a_link_to_a_missing_heading_is_refused() {
        let addresses = [("a", "a.html")].map(|(a, b)| (a.to_owned(), b.to_owned()));
        let wants = |id: &str| {
            let page = Page {
                headings: vec![Heading {
                    level: 1,
                    id: "there".to_owned(),
                    text: String::new(),
                }],
                wanted: [("a.html".to_owned(), id.to_owned())].into(),
                ..Page::default()
            };
            check_headings(&[("a", page)].into(), &addresses.clone().into())
        };
        assert!(wants("there").is_ok());
        assert!(wants("gone").is_err());
    }

    #[test]
    fn headings_get_githubs_ids_and_a_page_has_one_title() {
        let ids = |markdown: &str| -> Vec<String> {
            let headings = page(markdown).unwrap().headings;
            headings.into_iter().map(|heading| heading.id).collect()
        };
        assert_eq!(
            ids(
                "# A\n\n## 1b. Install the `x` tool\n\n## What is it?\n\n## What is it?\n\n## C_d – e"
            ),
            [
                "a",
                "1b-install-the-x-tool",
                "what-is-it",
                "what-is-it-1",
                "c_d--e"
            ]
        );
        for wrong in ["text\n\n# A", "# A\n\n# B", "## A", ""] {
            assert!(page(wrong).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn a_table_names_its_columns_or_its_rows() {
        let columns = body("## Notes & \"x\"\n\n| a | b |\n|---|---|\n| `1` | 2 |");
        assert!(columns.contains(
            "role=\"group\" aria-label=\"Table 1: Notes &amp; &quot;x&quot;\" tabindex=\"0\""
        ));
        assert!(columns.contains(
            "<tr><th scope=\"col\">a</th><th scope=\"col\">b</th></tr>\n\
             <tr><td><code>1</code></td><td>2</td></tr>"
        ));
        let rows = body("| | |\n|---|---|\n| **a** | 1 |");
        assert!(rows.contains(
            "<table>\n<tr><th scope=\"row\"><strong>a</strong></th><td>1</td></tr>\n</table>"
        ));
    }

    #[test]
    fn a_diagram_becomes_a_link() {
        let html = body("```mermaid\nflowchart LR\n  A --> B\n```\n\nafter");
        assert!(html.contains("blob/main/docs/how-to/a.md\">See it on GitHub</a>"));
        assert!(!html.contains("flowchart") && html.contains("<p>after</p>"));
    }

    /// The site as it is in the repository: every page has one `h1`, no script and the policy,
    /// and every link between pages leads to one.
    #[test]
    fn the_site_builds() {
        let pages = build(&crate::workspace_root().unwrap()).unwrap();
        assert!(pages.contains_key("index.html") && pages.contains_key(ALL_PAGES));
        for (address, html) in &pages {
            assert_eq!(html.matches("<h1").count(), 1, "{address}");
            assert!(!html.contains("<script"), "{address}");
            assert!(html.contains(POLICY), "{address}");
            let depth = address.matches('/').count();
            for link in html.split("href=\"").skip(1) {
                let to = link.split(['"', '#']).next().unwrap();
                if to.is_empty() || to.contains(':') || to.contains("assets/") {
                    continue;
                }
                let to = to.strip_prefix(&"../".repeat(depth)).unwrap();
                assert!(pages.contains_key(to), "{address}: {to}");
            }
        }
    }
}
