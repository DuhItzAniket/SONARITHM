// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Following a file that grows (07 "Followed CSV files").
//!
//! `Tail` finds the bytes that are new and [`Lines`] turns them into messages, without
//! any I/O of its own, so it can be tested and fuzzed on bytes alone.
//!
//! **Only new lines become rows.** When following starts, the first lines of the file are
//! read to learn its columns ([`CsvLayout`]). They go no further than the layout.
//!
//! **The same file or another one.** The reader keeps the last 256 bytes it read. Each
//! read starts with those bytes, so a file that was truncated or rewritten in place shows
//! itself in the read that would have been wrong. While nothing new comes, every
//! tenth read (one a second) opens the path again instead of the file it holds: when the first
//! and the last bytes read are still in their places, it goes on there; otherwise the path
//! holds another file. The file system's identity (inode or file ID) is never asked, so a
//! file system that gives a new file an old identity changes nothing.

use std::fs::File;
use std::io::{Read, Seek as _, SeekFrom};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{Map, Number, Value};
use sonarithm_data::{CsvKind, CsvLayout, CsvLine, CsvOptions, CsvValue};

use crate::connection::Reader;
use crate::decode::{self, MAX_MESSAGE, Message, Received};
use crate::schema::{FieldKind, MessageSchema};
use crate::transports::READ_TIMEOUT;

/// Bytes at the start of a file read to learn its columns, as the importer's sniffing.
const LEARN_BYTES: usize = 64 * 1024;

/// Lines used to learn the columns, as the importer's sniffing.
const LEARN_LINES: usize = 100;

/// The longest new rows wait for a column that has had no value yet.
const LEARN_FOR: Duration = Duration::from_secs(2);

/// The most bytes one read takes.
const READ_BYTES: usize = MAX_MESSAGE;

/// Bytes kept from the start and the end of what was read, to recognise the file.
const MARK: usize = 256;

/// Reads without new bytes before the path is opened again: once a second.
const QUIET_READS: u32 = 10;

/// The most lines a quoted field may take before its quote counts as never closed.
const OPEN_LINES: usize = 100;

/// The most bytes a quoted field may take before its quote counts as never closed.
const OPEN_BYTES: usize = 64 * 1024;

/// Turns the bytes of a followed file into messages.
#[derive(Debug)]
pub struct Lines {
    options: CsvOptions,
    mode: Mode,
    /// The stream's columns, fixed by its schema or by the first layout.
    columns: Option<Vec<(String, CsvKind)>>,
    /// The first layout's names, in the file's order, and whether a header gave them.
    first: Option<(Vec<String>, bool)>,
    /// The columns already told to hold numbers that could be read two ways.
    unsettled: Vec<String>,
    /// The unfinished last line.
    pending: Vec<u8>,
    /// The rest of a line that is too long is passed over.
    skipping: bool,
    /// The lines of a record whose quoted field is still open.
    open: Vec<Vec<u8>>,
    out: Received,
}

/// How the file's lines are read.
#[derive(Debug)]
enum Mode {
    /// Not known yet.
    Learning(Learning),
    /// JSON objects, or numbers separated by spaces: [`decode::line`].
    Plain,
    /// CSV by the importer's rules.
    Csv(Box<CsvLayout>),
}

/// Lines collected until the layout is known.
#[derive(Debug, Default)]
struct Learning {
    /// Lines that were in the file before following started. They are never rows.
    seed: Vec<u8>,
    /// New lines, which are rows once the columns are known.
    held: Vec<Vec<u8>>,
    /// When the first new line came.
    since: Option<Instant>,
}

impl Lines {
    /// A reader for one stream. `columns` are the stream's, when its schema declares them.
    #[must_use]
    pub fn new(options: CsvOptions, columns: Option<Vec<(String, FieldKind)>>) -> Self {
        let columns = columns.map(|columns| {
            columns
                .into_iter()
                .map(|(name, kind)| (name, csv_kind(kind)))
                .collect()
        });
        Self {
            options,
            mode: Mode::Learning(Learning::default()),
            columns,
            first: None,
            unsettled: Vec::new(),
            pending: Vec::new(),
            skipping: false,
            open: Vec::new(),
            out: Received::default(),
        }
    }

    /// Learns the columns from the file's first lines, which are not new and never become
    /// rows. `head` ends with a line break; what is beyond the sample is ignored.
    pub fn seed(&mut self, head: &[u8]) {
        let mut seed = Vec::new();
        for line in head
            .split_inclusive(|byte| *byte == b'\n')
            .take(LEARN_LINES)
        {
            if seed.len() + line.len() > LEARN_BYTES {
                break;
            }
            seed.extend_from_slice(line);
        }
        self.mode = Mode::Learning(Learning {
            seed,
            ..Learning::default()
        });
        self.learn(false);
    }

    /// Takes new bytes. Whole lines become messages; an unfinished one waits.
    pub fn push(&mut self, bytes: &[u8]) {
        for piece in bytes.split_inclusive(|byte| *byte == b'\n') {
            let whole = piece.ends_with(b"\n");
            if self.skipping {
                self.skipping = !whole;
                continue;
            }
            if self.pending.len() + piece.len() > MAX_MESSAGE {
                self.pending = Vec::new();
                self.out.unreadable += 1;
                self.skipping = !whole;
                continue;
            }
            self.pending.extend_from_slice(piece);
            if whole {
                let line = std::mem::take(&mut self.pending);
                self.line(line);
            }
        }
    }

    /// The messages since the last call. Rows that have waited long enough for the columns
    /// to be learned are among them.
    #[must_use]
    pub fn take(&mut self) -> Received {
        self.learn(false);
        std::mem::take(&mut self.out)
    }

    /// The next bytes are those of another file, from its start. What the old one left
    /// unfinished cannot be read any more; the stream keeps its columns.
    pub fn restart(&mut self) {
        self.learn(true);
        if let Mode::Learning(learning) = &self.mode {
            self.out.unreadable += count(&learning.held);
        }
        if !self.pending.is_empty() {
            self.out.unreadable += 1;
        }
        self.out.unreadable += count(&self.open);
        self.pending = Vec::new();
        self.open = Vec::new();
        self.skipping = false;
        self.mode = Mode::Learning(Learning::default());
    }

    fn line(&mut self, line: Vec<u8>) {
        let line = match line.strip_prefix(b"\xef\xbb\xbf") {
            Some(rest) => rest.to_vec(),
            None => line,
        };
        match &mut self.mode {
            Mode::Learning(learning) => {
                if line.iter().all(u8::is_ascii_whitespace) {
                    return;
                }
                learning.held.push(line);
                learning.since.get_or_insert_with(Instant::now);
                self.learn(false);
            }
            Mode::Plain => self.plain(&line),
            Mode::Csv(_) => self.csv(line),
        }
    }

    /// Decides how the file is read, once its first lines tell, and reads the lines that
    /// waited. `now`: nothing more will come, so what is known has to do.
    fn learn(&mut self, now: bool) {
        let Mode::Learning(learning) = &self.mode else {
            return;
        };
        let mut sample = learning.seed.clone();
        for line in &learning.held {
            sample.extend_from_slice(line);
        }
        let lines = sample.split_inclusive(|byte| *byte == b'\n').count();
        let full = lines >= LEARN_LINES || sample.len() >= LEARN_BYTES;
        let waited = now || full || learning.since.is_some_and(|at| at.elapsed() >= LEARN_FOR);
        let mode = if is_plain(&sample) {
            Mode::Plain
        } else {
            match CsvLayout::learn(&sample, &self.options) {
                Ok(Some(layout)) if layout.is_settled() || (waited && layout.is_header_known()) => {
                    Mode::Csv(Box::new(self.adopt(layout)))
                }
                Ok(_) => {
                    // So many lines and not two records: the first one has a quote that is
                    // never closed. It goes, and the rest is looked at again.
                    if full {
                        self.forget_first();
                        self.learn(now);
                    }
                    return;
                }
                // More fields than a table may have: these lines cannot be a table's.
                Err(_) => {
                    self.out.unreadable += count(&learning.held);
                    self.mode = Mode::Learning(Learning::default());
                    return;
                }
            }
        };
        let title = match &mode {
            Mode::Csv(layout) => layout.preamble(),
            _ => 0,
        };
        let Mode::Learning(learning) = std::mem::replace(&mut self.mode, mode) else {
            return;
        };
        // Lines above the header are not rows. Those of the seed are not among the held.
        let seeded = learning
            .seed
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.iter().all(u8::is_ascii_whitespace))
            .count();
        for line in learning.held.into_iter().skip(title.saturating_sub(seeded)) {
            self.line(line);
        }
    }

    /// Takes the first line out of what the columns are learned from, or all the lines from
    /// before following started.
    fn forget_first(&mut self) {
        if let Mode::Learning(learning) = &mut self.mode {
            if !learning.seed.is_empty() {
                learning.seed.clear();
            } else if !learning.held.is_empty() {
                learning.held.remove(0);
                self.out.unreadable += 1;
            }
        }
    }

    /// Fits a layout to the stream, and tells which of its columns hold numbers that could
    /// be read two ways.
    fn adopt(&mut self, layout: CsvLayout) -> CsvLayout {
        let layout = self.fit(layout);
        let names: Vec<String> = layout.unsettled().map(str::to_owned).collect();
        self.tell_unsettled(names);
        layout
    }

    /// Tells each of the stream's columns once.
    fn tell_unsettled(&mut self, names: Vec<String>) {
        for name in names {
            let known = self.columns.as_deref().unwrap_or_default();
            if known.iter().any(|(column, _)| *column == name) && !self.unsettled.contains(&name) {
                self.unsettled.push(name.clone());
                self.out.unsettled.push(name);
            }
        }
    }

    /// The first layout gives the stream its columns; a later one keeps them, and is
    /// reported when its own differ.
    fn fit(&mut self, layout: CsvLayout) -> CsvLayout {
        let own: Vec<String> = layout.columns().iter().map(|(n, _)| n.clone()).collect();
        let Some((names, had_header)) = &self.first else {
            self.first = Some((own, layout.has_header()));
            return if let Some(columns) = &self.columns {
                layout.with_kinds(columns)
            } else {
                let columns = layout.columns().to_vec();
                self.out.fields = Some(
                    columns
                        .iter()
                        .map(|(name, kind)| (name.clone(), field_kind(*kind)))
                        .collect(),
                );
                self.columns = Some(columns);
                layout
            };
        };
        // Without a header on either side the position is all there is to go by.
        let by_position = names.len() == own.len() && !(*had_header && layout.has_header());
        let same = own.len() == names.len() && own.iter().all(|name| names.contains(name));
        if !same && (layout.has_header() || !by_position) {
            self.out.columns_changed = true;
        }
        let layout = if by_position {
            layout.with_names(names.iter().map(String::as_str))
        } else {
            layout
        };
        layout.with_kinds(self.columns.as_deref().unwrap_or_default())
    }

    fn plain(&mut self, line: &[u8]) {
        if line.iter().all(u8::is_ascii_whitespace) {
            return;
        }
        let Ok(line) = std::str::from_utf8(line) else {
            self.out.unreadable += 1;
            return;
        };
        let told = self.out.fields.is_some();
        self.out.push_line(line);
        if self.columns.is_some() {
            if !told {
                self.out.fields = None; // the stream has its columns
            }
            return;
        }
        // The first message decides the columns, as for every stream without a schema. They
        // are kept here too, for a CSV file that takes this one's place.
        let named = self.out.fields.is_none();
        let fields = self.out.fields.clone().or_else(|| {
            let message = self.out.messages.last()?;
            let schema = MessageSchema::from_message(message).ok()?;
            let fields = schema.fields().iter();
            Some(
                fields
                    .map(|(name, kind, _)| (name.clone(), *kind))
                    .collect(),
            )
        });
        if let Some(fields) = fields {
            self.first = Some((fields.iter().map(|f| f.0.clone()).collect(), named));
            self.columns = Some(
                fields
                    .into_iter()
                    .map(|(name, kind)| (name, csv_kind(kind)))
                    .collect(),
            );
        }
    }

    fn csv(&mut self, line: Vec<u8>) {
        let Mode::Csv(layout) = &self.mode else {
            return;
        };
        // A log may hold JSON lines among the others.
        if self.open.is_empty()
            && line.starts_with(b"{")
            && let Ok(message) = decode::json_message(&line)
        {
            self.out.messages.push(message);
            return;
        }
        let quoted = line.contains(&b'"');
        let read = if self.open.is_empty() {
            layout.read(&line)
        } else if quoted {
            layout.read(&[self.open.concat(), line.clone()].concat())
        } else {
            // Without a quote in it, the line cannot close the field.
            CsvLine::Open
        };
        match read {
            CsvLine::Open => {
                self.open.push(line);
                let bytes: usize = self.open.iter().map(Vec::len).sum();
                if self.open.len() >= OPEN_LINES || bytes >= OPEN_BYTES {
                    // The quote was no quote: only its own line is lost.
                    self.out.unreadable += 1;
                    for line in std::mem::take(&mut self.open).into_iter().skip(1) {
                        self.csv(line);
                    }
                }
                return;
            }
            CsvLine::Header | CsvLine::Blank => {}
            CsvLine::NewHeader(next) => {
                let next = self.adopt(*next);
                self.mode = Mode::Csv(Box::new(next));
            }
            CsvLine::Row {
                values,
                repaired,
                unsettled,
            } => {
                let unsettled: Vec<String> = unsettled
                    .into_iter()
                    .filter_map(|index| Some(layout.columns().get(index)?.0.clone()))
                    .collect();
                let known = self.columns.as_deref().unwrap_or_default();
                let mut found = false;
                let mut object = Map::new();
                for ((name, _), value) in layout.columns().iter().zip(values) {
                    if !known.iter().any(|(column, _)| column == name) {
                        continue;
                    }
                    found = true;
                    let value = match value {
                        CsvValue::Number(number) => Number::from_f64(number).map(Value::Number),
                        CsvValue::Boolean(boolean) => Some(Value::Bool(boolean)),
                        CsvValue::Text(text) => Some(Value::String(text)),
                        _ => None,
                    };
                    object.insert(name.clone(), value.unwrap_or(Value::Null));
                }
                if found {
                    self.out.messages.push(Message {
                        repaired,
                        ..Message::from(object)
                    });
                } else {
                    // Nothing in this file belongs to the stream's columns.
                    self.out.unreadable += 1;
                }
                self.tell_unsettled(unsettled);
            }
            _ => self.out.unreadable += 1,
        }
        self.open.clear();
    }
}

fn count(lines: &[Vec<u8>]) -> u64 {
    u64::try_from(lines.len()).unwrap_or(u64::MAX)
}

fn csv_kind(kind: FieldKind) -> CsvKind {
    match kind {
        FieldKind::Number => CsvKind::Number,
        FieldKind::Boolean => CsvKind::Boolean,
        FieldKind::Text => CsvKind::Text,
    }
}

fn field_kind(kind: CsvKind) -> FieldKind {
    match kind {
        CsvKind::Number => FieldKind::Number,
        CsvKind::Boolean => FieldKind::Boolean,
        _ => FieldKind::Text,
    }
}

/// Whether the sample is no CSV: its first line starts a JSON object, or its last one is two
/// or more numbers separated by spaces alone.
fn is_plain(sample: &[u8]) -> bool {
    let mut lines = sample
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.iter().all(u8::is_ascii_whitespace));
    let Some(first) = lines.next() else {
        return false;
    };
    let last = lines.next_back().unwrap_or(first);
    first.trim_ascii_start().starts_with(b"{")
        || (!last.iter().any(|byte| b",;\t|\"".contains(byte))
            && std::str::from_utf8(last)
                .is_ok_and(|text| decode::line(text).is_ok_and(|numbers| numbers.len() > 1)))
}

/// Follows a file: the lines added after it started.
pub(crate) struct Tail {
    path: PathBuf,
    file: Option<File>,
    /// Where the next read starts, once following has started.
    position: Option<u64>,
    /// The first bytes of the file, at most [`MARK`] and never beyond `position`.
    head: Vec<u8>,
    /// The last bytes before `position`, at most [`MARK`].
    mark: Vec<u8>,
    quiet: u32,
    lines: Lines,
}

/// What a file holds at the reading position.
enum Found {
    /// The bytes after it.
    New(Vec<u8>),
    /// Not the bytes read before: another file, or this one truncated or rewritten.
    Another,
}

impl Tail {
    pub(crate) fn new(
        path: PathBuf,
        options: CsvOptions,
        columns: Option<Vec<(String, FieldKind)>>,
    ) -> Self {
        Self {
            path,
            file: None,
            position: None,
            head: Vec::new(),
            mark: Vec::new(),
            quiet: 0,
            lines: Lines::new(options, columns),
        }
    }

    /// Finds the end of the last whole line, where following starts, and learns the columns
    /// from the first lines.
    fn start(&mut self, file: &mut File) -> Result<(), String> {
        let end = file.seek(SeekFrom::End(0)).map_err(|err| err.to_string())?;
        let base = end.saturating_sub(to_u64(MAX_MESSAGE));
        let last = read_at(file, base, MAX_MESSAGE)?;
        let line = last
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(0, |at| at + 1);
        // Half of a line longer than any that can be read: it is counted, not read.
        self.lines.skipping = line == 0 && base > 0;
        self.lines.out.unreadable += u64::from(self.lines.skipping);
        let kept = if self.lines.skipping {
            last.len()
        } else {
            line
        };
        let position = base + to_u64(kept);
        let mut head = read_at(file, 0, LEARN_BYTES)?;
        utf_16(&head)?;
        head.truncate(usize::try_from(position).unwrap_or(usize::MAX));
        self.mark = last_bytes(last.get(..kept).unwrap_or_default());
        self.head = head.iter().copied().take(MARK).collect();
        let whole = head
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(0, |at| at + 1);
        self.lines.seed(head.get(..whole).unwrap_or_default());
        self.position = Some(position);
        Ok(())
    }

    /// The new bytes, of the file held or of the one that has taken its place.
    fn next_bytes(&mut self) -> Result<Vec<u8>, String> {
        let position = self.position.unwrap_or(0);
        if self.quiet >= QUIET_READS {
            self.quiet = 0;
            // While a file is being replaced the path may lead nowhere: go on as before.
            if let Ok(mut file) = File::open(&self.path) {
                let same = read_at(&mut file, 0, self.head.len())? == self.head;
                match find(&mut file, position, &self.mark)? {
                    Found::New(bytes) if same => {
                        self.file = Some(file);
                        return Ok(bytes);
                    }
                    _ => {
                        // The old file first, to its end.
                        if let Found::New(bytes) = self.find_in_held(position)?
                            && !bytes.is_empty()
                        {
                            return Ok(bytes);
                        }
                        self.file = Some(file);
                        self.restart();
                        return self.first_bytes();
                    }
                }
            }
        }
        match self.find_in_held(position)? {
            Found::New(bytes) => Ok(bytes),
            Found::Another => {
                self.restart();
                self.first_bytes()
            }
        }
    }

    fn find_in_held(&mut self, position: u64) -> Result<Found, String> {
        let file = self.file.as_mut().ok_or("the file is not open")?;
        find(file, position, &self.mark)
    }

    /// The first bytes of the file held, after a restart.
    fn first_bytes(&mut self) -> Result<Vec<u8>, String> {
        match self.find_in_held(0)? {
            Found::New(bytes) => Ok(bytes),
            Found::Another => Ok(Vec::new()),
        }
    }

    /// The path holds another file, read from its start.
    fn restart(&mut self) {
        self.lines.restart();
        self.position = Some(0);
        self.head.clear();
        self.mark.clear();
    }
}

impl Reader for Tail {
    fn open(&mut self) -> Result<(), String> {
        let mut file = File::open(&self.path).map_err(|err| err.to_string())?;
        // After a lost connection it goes on where it was; the first read finds out whether
        // it is still the same file.
        if self.position.is_none() {
            self.start(&mut file)?;
        }
        self.file = Some(file);
        Ok(())
    }

    fn read(&mut self) -> Result<Received, String> {
        let bytes = self.next_bytes()?;
        if bytes.is_empty() {
            self.quiet = self.quiet.saturating_add(1);
        } else {
            self.quiet = 0;
            if self.position == Some(0)
                && let Err(error) = utf_16(&bytes)
            {
                // `open` starts over and refuses the file, waiting longer each time.
                self.position = None;
                return Err(error);
            }
            let room = MARK.saturating_sub(self.head.len());
            self.head.extend(bytes.iter().take(room));
            self.mark.extend_from_slice(&bytes);
            self.mark = last_bytes(&self.mark);
            self.position = self.position.map(|at| at + to_u64(bytes.len()));
            self.lines.push(&bytes);
        }
        let received = self.lines.take();
        if received.is_empty() {
            std::thread::sleep(READ_TIMEOUT);
        }
        Ok(received)
    }
}

/// The bytes of `file` from `position` on, if `mark` still stands before it.
fn find(file: &mut File, position: u64, mark: &[u8]) -> Result<Found, String> {
    let from = position.saturating_sub(to_u64(mark.len()));
    let mut bytes = read_at(file, from, mark.len() + READ_BYTES)?;
    if !bytes.starts_with(mark) {
        return Ok(Found::Another);
    }
    bytes.drain(..mark.len());
    Ok(Found::New(bytes))
}

/// At most `most` bytes of `file` from `from` on.
fn read_at(file: &mut File, from: u64, most: usize) -> Result<Vec<u8>, String> {
    file.seek(SeekFrom::Start(from))
        .map_err(|err| err.to_string())?;
    let mut bytes = Vec::new();
    file.by_ref()
        .take(to_u64(most))
        .read_to_end(&mut bytes)
        .map_err(|err| err.to_string())?;
    Ok(bytes)
}

fn last_bytes(bytes: &[u8]) -> Vec<u8> {
    bytes
        .get(bytes.len().saturating_sub(MARK)..)
        .unwrap_or_default()
        .to_vec()
}

/// Refuses UTF-16 text by its byte-order mark: its lines cannot be told apart byte by byte.
fn utf_16(start: &[u8]) -> Result<(), String> {
    if start.starts_with(b"\xff\xfe") || start.starts_with(b"\xfe\xff") {
        return Err("the file is UTF-16 text, which cannot be followed; write it as UTF-8".into());
    }
    Ok(())
}

fn to_u64(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn lines(seed: &str) -> Lines {
        let mut lines = Lines::new(CsvOptions::new(), None);
        lines.seed(seed.as_bytes());
        lines
    }

    fn objects(received: &Received) -> Value {
        received
            .messages
            .iter()
            .map(|message| Value::Object(message.object.clone()))
            .collect()
    }

    fn names(received: &Received) -> Vec<&str> {
        received
            .fields
            .iter()
            .flatten()
            .map(|(name, _)| name.as_str())
            .collect()
    }

    /// Lets the wait for a column's first value run out.
    fn wait_out(lines: &mut Lines) {
        if let Mode::Learning(learning) = &mut lines.mode {
            learning.since = Instant::now().checked_sub(LEARN_FOR);
        }
    }

    #[test]
    fn the_first_lines_teach_the_columns_and_are_never_rows() {
        let mut lines = lines("time,station,temp\n2026-12-26,north,21.5\n");
        let start = lines.take();
        assert!(start.messages.is_empty(), "{start:?}");
        assert_eq!(names(&start), ["time", "station", "temp"], "file order");
        lines.push(b"2026-12-27,south,20\n");
        assert_eq!(
            objects(&lines.take()),
            json!([{ "time": "2026-12-27", "station": "south", "temp": 20.0 }])
        );
    }

    #[test]
    fn an_empty_file_learns_from_its_new_lines_and_plays_them() {
        let mut lines = lines("");
        lines.push(b"Station north\n");
        lines.push(b"t,temp\n");
        assert!(lines.take().is_empty());
        lines.push(b"1,20\n2,21\n");
        let received = lines.take();
        assert_eq!(names(&received), ["t", "temp"]);
        assert_eq!(
            objects(&received),
            json!([{ "t": 1.0, "temp": 20.0 }, { "t": 2.0, "temp": 21.0 }])
        );
        assert_eq!(received.unreadable, 0, "neither the title nor the header");
    }

    #[test]
    fn a_header_alone_waits_for_the_first_row() {
        let mut lines = lines("t,temp\n");
        assert!(lines.take().is_empty());
        lines.push(b"1,20\n");
        let received = lines.take();
        assert_eq!(objects(&received), json!([{ "t": 1.0, "temp": 20.0 }]));
    }

    #[test]
    fn rows_wait_for_a_columns_first_value_only_so_long() {
        let mut lines = lines("t,temp,note\n");
        lines.push(b"1,20,\n");
        assert!(lines.take().is_empty());
        lines.push(b"2,21,3\n");
        let received = lines.take();
        assert_eq!(received.messages.len(), 2);
        let kinds: Vec<FieldKind> = received.fields.iter().flatten().map(|f| f.1).collect();
        assert_eq!(kinds, [FieldKind::Number; 3], "the third value told");

        let mut lines = self::lines("t,temp,note\n");
        lines.push(b"1,20,\n");
        wait_out(&mut lines);
        assert_eq!(
            objects(&lines.take()),
            json!([{ "t": 1.0, "temp": 20.0, "note": null }])
        );
    }

    #[test]
    fn without_a_header_the_names_go_by_number() {
        let mut lines = lines("");
        lines.push(b"0,1,2,3,4,5,6,7,8,9,10,11\n");
        let received = lines.take();
        assert_eq!(received.messages.len(), 1, "numbers are data at once");
        let expected: Vec<String> = (0..12).map(|index| format!("v{index}")).collect();
        assert_eq!(names(&received), expected);
    }

    #[test]
    fn other_lines_are_read_as_from_a_serial_port() {
        let mut lines = lines("");
        lines.push(b"1  2\n3 4\n");
        assert_eq!(
            objects(&lines.take()),
            json!([{ "v0": 1.0, "v1": 2.0 }, { "v0": 3.0, "v1": 4.0 }])
        );
        // Words above numbers with spaces between them.
        let mut lines = self::lines("t temp\n1 20\n");
        lines.push(b"2 21\nlost\n");
        let received = lines.take();
        assert_eq!(objects(&received), json!([{ "v0": 2.0, "v1": 21.0 }]));
        assert_eq!(received.unreadable, 1);
        let mut lines = self::lines("{\"t\": 0}\n");
        lines.push(b"{\"t\": 1, \"on\": true}\n{ broken\n");
        let received = lines.take();
        assert_eq!(objects(&received), json!([{ "t": 1, "on": true }]));
        assert_eq!((received.unreadable, received.fields), (1, None));
    }

    #[test]
    fn a_line_that_cannot_be_read_is_counted_and_the_next_one_is_read() {
        let mut lines = lines("t,place\n1,a\n");
        lines.push(b"2,Caf\xe9\n3,b\n");
        let received = lines.take();
        assert_eq!(objects(&received), json!([{ "t": 3.0, "place": "b" }]));
        assert_eq!(received.unreadable, 1);
        // Longer than any message.
        lines.push(&vec![b'9'; MAX_MESSAGE]);
        lines.push(b"999");
        lines.push(b"9\n4,c\n");
        let received = lines.take();
        assert_eq!(objects(&received), json!([{ "t": 4.0, "place": "c" }]));
        assert_eq!(received.unreadable, 1);
        assert_eq!(lines.pending, Vec::<u8>::new());
    }

    #[test]
    fn a_quoted_field_may_go_on_and_a_lost_quote_costs_one_line() {
        let mut lines = lines("t,note\n1,a\n");
        let _ = lines.take(); // the columns
        lines.push(b"2,\"two\n");
        assert!(lines.take().is_empty());
        lines.push(b"lines\"\n");
        assert_eq!(
            objects(&lines.take()),
            json!([{ "t": 2.0, "note": "two\nlines" }])
        );
        lines.push(b"3,\"never closed\n");
        for t in 0..OPEN_LINES {
            lines.push(format!("{t},x\n").as_bytes());
        }
        let received = lines.take();
        assert_eq!(received.messages.len(), OPEN_LINES);
        assert_eq!(received.unreadable, 1);
    }

    #[test]
    fn a_lost_quote_in_the_first_line_does_not_hold_the_rows_for_ever() {
        let mut lines = lines("");
        lines.push(b"\"lost,1\n");
        for t in 0..LEARN_LINES {
            lines.push(format!("{t},2\n").as_bytes());
        }
        let received = lines.take();
        assert_eq!(received.messages.len(), LEARN_LINES);
        assert_eq!(received.unreadable, 1);
    }

    #[test]
    fn a_half_line_waits_for_its_end() {
        let mut lines = lines("1,10\n");
        let _ = lines.take();
        lines.push(b"2,2");
        assert!(lines.take().is_empty());
        lines.push(b"0\n");
        assert_eq!(objects(&lines.take()), json!([{ "v0": 2.0, "v1": 20.0 }]));
    }

    #[test]
    fn changed_rows_are_marked() {
        let mut lines = lines("t,temp\n1,20\n");
        lines.push(b"2,broken\n3\n4,22,9\n5,23\n6,\n");
        let marked: Vec<bool> = lines.take().messages.iter().map(|m| m.repaired).collect();
        assert_eq!(marked, [true, true, true, false, false]);
    }

    #[test]
    fn a_repeated_header_is_no_row_and_changes_nothing() {
        let mut lines = lines("t,temp\n1,20\n");
        let _ = lines.take();
        lines.push(b"t,temp\n2,21\n");
        let received = lines.take();
        assert_eq!(objects(&received), json!([{ "t": 2.0, "temp": 21.0 }]));
        assert_eq!((received.unreadable, received.columns_changed), (0, false));
    }

    #[test]
    fn a_new_file_maps_its_columns_by_name() {
        let mut lines = lines("t,temp,note\n1,20,a\n");
        let _ = lines.take();
        lines.restart();
        lines.push(b"humidity,temp,t\n55,21,2\n");
        let received = lines.take();
        assert_eq!(objects(&received), json!([{ "temp": 21.0, "t": 2.0 }]));
        assert!(received.columns_changed);
        assert_eq!(received.fields, None, "the stream keeps its columns");
        // The same columns again: nothing to tell.
        lines.restart();
        lines.push(b"t,temp,note\n3,22,b\n");
        let received = lines.take();
        assert_eq!(
            objects(&received),
            json!([{ "t": 3.0, "temp": 22.0, "note": "b" }])
        );
        assert!(!received.columns_changed);
        // None of its columns is the stream's.
        lines.restart();
        lines.push(b"a,b\n1,2\n");
        let received = lines.take();
        assert_eq!((received.messages.len(), received.unreadable), (0, 1));
    }

    #[test]
    fn a_new_file_without_a_header_goes_by_position() {
        let mut lines = lines("t,temp\n1,20\n");
        let _ = lines.take();
        lines.restart();
        lines.push(b"2,21\n");
        let received = lines.take();
        assert_eq!(objects(&received), json!([{ "t": 2.0, "temp": 21.0 }]));
        assert!(!received.columns_changed);
        // A header that comes later does not rename the columns, but it is told.
        let mut lines = self::lines("1,20\n");
        let _ = lines.take();
        lines.restart();
        lines.push(b"t,temp\n2,21\n");
        let received = lines.take();
        assert_eq!(objects(&received), json!([{ "v0": 2.0, "v1": 21.0 }]));
        assert!(received.columns_changed);
    }

    #[test]
    fn a_csv_file_can_take_the_place_of_another_kind() {
        let mut lines = lines("1 20\n");
        lines.push(b"2 21\n");
        assert_eq!(names(&lines.take()), ["v0", "v1"]);
        lines.restart();
        lines.push(b"3,22\n");
        let received = lines.take();
        assert_eq!(objects(&received), json!([{ "v0": 3.0, "v1": 22.0 }]));
        assert_eq!((received.fields, received.columns_changed), (None, false));
        // JSON lines have names.
        let mut lines = self::lines("");
        lines.push(b"{\"t\": 1, \"temp\": 20}\n");
        let _ = lines.take();
        lines.restart();
        lines.push(b"temp,t,note\n21,2,a\n");
        let received = lines.take();
        assert_eq!(objects(&received), json!([{ "temp": 21.0, "t": 2.0 }]));
        assert_eq!((received.fields, received.columns_changed), (None, true));
    }

    #[test]
    fn what_a_replaced_file_left_unfinished_is_counted() {
        let mut lines = lines("t,note\n1,a\n");
        let _ = lines.take();
        lines.push(b"2,\"open\n3,hal");
        lines.restart();
        assert_eq!(lines.take().unreadable, 2);
    }

    #[test]
    fn a_declared_decimal_comma_is_the_importers() {
        let mut lines = Lines::new(CsvOptions::new().with_decimal_comma(), None);
        lines.push(b"t;temp\n1;21,5\n");
        assert_eq!(objects(&lines.take()), json!([{ "t": 1.0, "temp": 21.5 }]));
    }

    /// F-254: such numbers are never guessed, and each column is told once, also when its
    /// first such value comes late or another file takes this one's place.
    #[test]
    fn f_254_numbers_that_could_be_read_two_ways_are_told_once() {
        let mut lines = lines("t;temp;flow\n1;1,234;5\n");
        assert_eq!(lines.take().unsettled, ["temp"]);
        lines.push(b"2;2,500;6\n3;2,600;7,125\n4;2,700;8,125\n");
        let received = lines.take();
        assert_eq!(
            objects(&received),
            json!([
                { "t": 2.0, "temp": "2,500", "flow": 6.0 },
                { "t": 3.0, "temp": "2,600", "flow": null },
                { "t": 4.0, "temp": "2,700", "flow": null }
            ])
        );
        let marked: Vec<bool> = received.messages.iter().map(|m| m.repaired).collect();
        assert_eq!(marked, [false, true, true]);
        assert_eq!(received.unsettled, ["flow"]);
        lines.restart();
        lines.push(b"t;temp;flow\n5;1,111;9,125\n");
        assert_eq!(lines.take().unsettled, [""; 0]);
    }

    #[test]
    fn declared_columns_decide_the_types() {
        let columns = vec![("t".to_owned(), FieldKind::Number)];
        let mut lines = Lines::new(CsvOptions::new(), Some(columns));
        lines.push(b"t,code\nNA,007\n1,008\n");
        wait_out(&mut lines);
        let received = lines.take();
        assert_eq!(objects(&received), json!([{ "t": null }, { "t": 1.0 }]));
        assert_eq!(received.fields, None);
    }
}
