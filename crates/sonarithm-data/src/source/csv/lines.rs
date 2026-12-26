// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Reading a CSV file that grows, one record at a time (07 "Followed CSV files").
//!
//! A [`CsvLayout`] is what the file importer finds in a sample of the file: encoding,
//! preamble, delimiter, header, field names and which columns hold numbers. It is learned
//! with the importer's own functions, so a followed file has the columns the same file has
//! when it is opened. [`CsvLayout::read`] then reads each record by the same rules.
//!
//! Three things differ from the importer, because a stream cannot look at the whole file.
//! Without a header the columns are `v0`, `v1`, … (the names every stream without names
//! has), and dates stay text. A number such as `1,234` that comes later, in a column that
//! has not shown what its commas mean, is missing ([`CsvLine::Row`]'s `unsettled`): the
//! importer would keep that column as text (F-254).

use encoding_rs::Encoding;

use super::{CsvOptions, SNIFF_RECORDS, delimiter, encoding_of, parse};
use crate::bundle::Format;
use crate::error::DataError;
use crate::infer::text::{self, Commas, Scalar, Storage, TextOptions};
use crate::source::ReadOptions;
use crate::source::columns::{detect_header, unique_names};

/// What a column of a followed CSV file holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CsvKind {
    /// Numbers.
    Number,
    /// `true` and `false`.
    Boolean,
    /// Everything else, dates included.
    Text,
}

/// One value of a record.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum CsvValue {
    /// A finite number.
    Number(f64),
    /// `true` or `false`.
    Boolean(bool),
    /// Text, as written.
    Text(String),
    /// No value.
    Missing,
}

/// What a piece of a followed file is.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum CsvLine {
    /// A row, one value per column.
    Row {
        /// The values, in the columns' order.
        values: Vec<CsvValue>,
        /// Something was changed to fit: a value that does not fit its column became
        /// missing, a short row was padded or extra fields were left out.
        repaired: bool,
        /// The columns whose value is missing because it could be 1234 or 1.234.
        unsettled: Vec<usize>,
    },
    /// The header again. It is not a row.
    Header,
    /// Another header: the layout that follows it.
    NewHeader(Box<CsvLayout>),
    /// An empty line.
    Blank,
    /// A quoted field goes on in the next line: read again with that line added.
    Open,
    /// Not readable: bytes outside the file's encoding, more than one record, or a record
    /// none of whose values fits its column.
    Unreadable,
}

/// How a CSV file is laid out, learned from a sample of it.
#[derive(Clone, Debug, PartialEq)]
pub struct CsvLayout {
    encoding: &'static Encoding,
    delimiter: u8,
    options: TextOptions,
    /// The header's fields as written (trimmed), if the file has one.
    header: Option<Vec<String>>,
    columns: Vec<(String, CsvKind)>,
    /// What the sample showed about the commas of each column.
    commas: Vec<Commas>,
    preamble: usize,
    header_known: bool,
    settled: bool,
}

impl CsvLayout {
    /// Learns the layout from the first lines of a file, by the importer's rules. `None`
    /// for a sample without records.
    ///
    /// # Errors
    ///
    /// [`DataError::InvalidOption`] for an option that cannot be used, and
    /// [`DataError::LimitExceeded`] for more fields than a table may have.
    pub fn learn(sample: &[u8], options: &CsvOptions) -> Result<Option<Self>, DataError> {
        let (encoding, body) = encoding_of(sample, options.encoding.as_deref())?;
        let (decoded, _) = encoding.decode_without_bom_handling(body);
        let delimiter = delimiter(options, Format::Csv, &decoded)?;
        let Some(parsed) = parse(&decoded, delimiter, Format::Csv, &ReadOptions::default())? else {
            return Ok(None);
        };
        let text_options = options.text_options(delimiter);
        let first: Vec<&str> = parsed.first.iter().collect();
        // A first record of numbers alone is data: with no other record to compare it to,
        // the importer would take any distinct values for names.
        let numbers = first
            .iter()
            .any(|value| matches!(text::scalar(value, &text_options), Scalar::Number(_)))
            && first.iter().all(|value| {
                matches!(
                    text::scalar(value, &text_options),
                    Scalar::Number(_) | Scalar::Missing
                )
            });
        let header = options.header.unwrap_or_else(|| {
            !(parsed.rows == 0 && numbers) && detect_header(&first, &parsed.columns, &text_options)
        });
        let names = if header {
            let given: Vec<Option<&str>> = first.iter().map(|name| Some(*name)).collect();
            unique_names(Some(&given), first.len()).0
        } else {
            (0..first.len()).map(|index| format!("v{index}")).collect()
        };
        let mut filled = true;
        let mut columns = Vec::with_capacity(names.len());
        let mut commas = Vec::with_capacity(names.len());
        for ((name, column), value) in names.into_iter().zip(&parsed.columns).zip(&first) {
            let own = (!header).then_some(*value);
            let values = || own.into_iter().chain(column.values());
            filled &= values().any(|v| text::scalar(v, &text_options) != Scalar::Missing);
            let shown = text::commas_of(values(), &text_options);
            commas.push(shown);
            let kind = match text::storage_of(values(), &text_options) {
                _ if shown == Commas::Unsettled => CsvKind::Text,
                Storage::Int | Storage::Float => CsvKind::Number,
                Storage::Bool => CsvKind::Boolean,
                Storage::Date | Storage::Timestamp { .. } | Storage::Text => CsvKind::Text,
            };
            columns.push((name, kind));
        }
        let records = parsed.rows.saturating_add(1);
        let header_known = options.header.is_some() || records >= 2 || numbers;
        // One text column may be a title above a table that has not come yet.
        let table = columns.len() > 1 || columns.iter().any(|(_, kind)| *kind != CsvKind::Text);
        Ok(Some(Self {
            encoding,
            delimiter,
            options: text_options,
            header: header.then(|| first.iter().map(|name| name.trim().to_owned()).collect()),
            columns,
            commas,
            preamble: parsed.preamble,
            header_known,
            settled: header_known && (records >= super::to_u64(SNIFF_RECORDS) || (filled && table)),
        }))
    }

    /// The columns' names and kinds, in the file's order.
    #[must_use]
    pub fn columns(&self) -> &[(String, CsvKind)] {
        &self.columns
    }

    /// The names of the columns whose commas the sample did not settle: numbers such as
    /// `1,234` that could be 1234 or 1.234. The importer keeps them as text
    /// (`SNR-DATA-038`).
    pub fn unsettled(&self) -> impl Iterator<Item = &str> {
        self.columns
            .iter()
            .zip(&self.commas)
            .filter(|(_, commas)| **commas == Commas::Unsettled)
            .map(|((name, _), _)| name.as_str())
    }

    /// Whether the names come from a header; without one they are `v0`, `v1`, ….
    #[must_use]
    pub const fn has_header(&self) -> bool {
        self.header.is_some()
    }

    /// Records above the header that did not fit the table, such as a title.
    #[must_use]
    pub const fn preamble(&self) -> usize {
        self.preamble
    }

    /// Whether the sample could tell a header from a first row: it had two records, or one
    /// of numbers alone.
    #[must_use]
    pub const fn is_header_known(&self) -> bool {
        self.header_known
    }

    /// Whether more lines would hardly change the layout: every column has had a value, or
    /// the importer would not look at more records either.
    #[must_use]
    pub const fn is_settled(&self) -> bool {
        self.settled
    }

    /// The same layout with the kinds `known` gives to the columns it names, so a file that
    /// replaces another keeps the types of the stream's columns.
    #[must_use]
    pub fn with_kinds(mut self, known: &[(String, CsvKind)]) -> Self {
        for (name, kind) in &mut self.columns {
            if let Some((_, given)) = known.iter().find(|(other, _)| other == name) {
                *kind = *given;
            }
        }
        self
    }

    /// The same layout with other column names, by position. Names beyond the columns are
    /// ignored.
    #[must_use]
    pub fn with_names<'a>(mut self, names: impl IntoIterator<Item = &'a str>) -> Self {
        for ((name, _), given) in self.columns.iter_mut().zip(names) {
            given.clone_into(name);
        }
        self
    }

    /// Reads one line, or several when a quoted field holds line breaks
    /// ([`CsvLine::Open`]). `bytes` end with the last line's break.
    #[must_use]
    pub fn read(&self, bytes: &[u8]) -> CsvLine {
        let Some(line) = self
            .encoding
            .decode_without_bom_handling_and_without_replacement(bytes)
        else {
            return CsvLine::Unreadable;
        };
        let line = line.trim_end_matches(['\r', '\n']);
        if line.trim_matches(' ').is_empty() {
            return CsvLine::Blank;
        }
        // A sentinel record after the line shows whether the line ends inside quotes: the
        // sentinel is then part of the field, and only one record is read.
        let text = format!("{line}\n{SENTINEL}\n");
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(self.delimiter)
            .has_headers(false)
            .flexible(true)
            .from_reader(text.as_bytes());
        let mut records = reader.records();
        let Some(Ok(record)) = records.next() else {
            return CsvLine::Unreadable;
        };
        match (records.next(), records.next()) {
            (None, _) => return CsvLine::Open,
            (Some(Ok(last)), None) if last.len() == 1 && last.get(0) == Some("") => {}
            _ => return CsvLine::Unreadable,
        }
        let fields: Vec<&str> = record.iter().collect();
        self.header_line(&fields)
            .unwrap_or_else(|| self.row(&fields))
    }

    /// `fields` as a header: this file's again, or a new one that keeps at least half of
    /// its names. A row of text cannot be told from any other header, so it stays a row.
    fn header_line(&self, fields: &[&str]) -> Option<CsvLine> {
        let header = self.header.as_ref()?;
        let same =
            fields.len() == header.len() && fields.iter().zip(header).all(|(a, b)| a.trim() == b);
        if same {
            return Some(CsvLine::Header);
        }
        let known = fields
            .iter()
            .filter(|field| header.iter().any(|name| name == field.trim()))
            .count();
        let words = fields
            .iter()
            .all(|field| text::storage_of(std::iter::once(*field), &self.options) == Storage::Text);
        let distinct = fields.iter().enumerate().all(|(index, field)| {
            !field.trim().is_empty()
                && !fields
                    .iter()
                    .take(index)
                    .any(|other| other.trim() == field.trim())
        });
        if known == 0 || known * 2 < fields.len() || !words || !distinct {
            return None;
        }
        let given: Vec<Option<&str>> = fields.iter().map(|name| Some(*name)).collect();
        let (names, _) = unique_names(Some(&given), fields.len());
        let commas = names
            .iter()
            .map(|name| {
                let known = self.columns.iter().position(|(column, _)| column == name);
                known.map_or(Commas::None, |index| self.commas_at(index))
            })
            .collect();
        let columns = names
            .into_iter()
            .map(|name| (name, CsvKind::Text))
            .collect();
        let layout = Self {
            header: Some(fields.iter().map(|name| name.trim().to_owned()).collect()),
            columns,
            commas,
            preamble: 0,
            ..self.clone()
        };
        Some(CsvLine::NewHeader(Box::new(
            layout.with_kinds(&self.columns),
        )))
    }

    fn commas_at(&self, index: usize) -> Commas {
        self.commas.get(index).copied().unwrap_or_default()
    }

    fn row(&self, fields: &[&str]) -> CsvLine {
        let mut repaired = fields.len() != self.columns.len();
        let mut written = false;
        let mut kept = false;
        let mut unsettled = Vec::new();
        let values = self
            .columns
            .iter()
            .enumerate()
            .map(|(index, (_, kind))| {
                let field = fields.get(index).copied().unwrap_or_default();
                let value = if *kind == CsvKind::Number
                    && self.commas_at(index) != Commas::Thousands
                    && text::is_unsettled(field, &self.options)
                {
                    unsettled.push(index);
                    None
                } else {
                    self.value(field, *kind)
                };
                match value {
                    Some(CsvValue::Missing) => {}
                    Some(_) => (written, kept) = (true, true),
                    None => (written, repaired) = (true, true),
                }
                value.unwrap_or(CsvValue::Missing)
            })
            .collect();
        if written && !kept && unsettled.is_empty() {
            return CsvLine::Unreadable;
        }
        CsvLine::Row {
            values,
            repaired,
            unsettled,
        }
    }

    /// The value of `field` in a column of `kind`, or `None` when it does not fit.
    fn value(&self, field: &str, kind: CsvKind) -> Option<CsvValue> {
        if kind == CsvKind::Text {
            // As in the importer: only a blank cell is missing, so a code `NA` is kept.
            return Some(if field.trim().is_empty() {
                CsvValue::Missing
            } else {
                CsvValue::Text(field.to_owned())
            });
        }
        match (text::scalar(field, &self.options), kind) {
            (Scalar::Missing, _) => Some(CsvValue::Missing),
            (Scalar::Number(number), CsvKind::Number) => Some(CsvValue::Number(number)),
            (Scalar::Boolean(boolean), CsvKind::Boolean) => Some(CsvValue::Boolean(boolean)),
            _ => None,
        }
    }
}

/// The record read after a line to see whether the line is complete: one empty, quoted field,
/// which no delimiter splits and which cannot close an open quote (`""` is an escaped one).
const SENTINEL: &str = "\"\"";

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::source::read_bytes;

    fn learn(sample: &str) -> CsvLayout {
        learn_with(sample.as_bytes(), &CsvOptions::new())
    }

    fn learn_with(sample: &[u8], options: &CsvOptions) -> CsvLayout {
        CsvLayout::learn(sample, options).unwrap().unwrap()
    }

    fn columns(layout: &CsvLayout) -> Vec<(&str, CsvKind)> {
        layout
            .columns()
            .iter()
            .map(|(name, kind)| (name.as_str(), *kind))
            .collect()
    }

    fn row(values: Vec<CsvValue>) -> CsvLine {
        CsvLine::Row {
            values,
            repaired: false,
            unsettled: Vec::new(),
        }
    }

    fn text(value: &str) -> CsvValue {
        CsvValue::Text(value.to_owned())
    }

    #[test]
    fn a_header_names_the_columns_and_dates_stay_text() {
        let layout = learn("time,station,temp\n2026-12-26,north,21.5\n");
        assert_eq!(
            columns(&layout),
            [
                ("time", CsvKind::Text),
                ("station", CsvKind::Text),
                ("temp", CsvKind::Number)
            ]
        );
        assert!(layout.has_header() && layout.is_settled());
        assert_eq!(
            layout.read(b"2026-12-27,south,-3\r\n"),
            row(vec![
                text("2026-12-27"),
                text("south"),
                CsvValue::Number(-3.0)
            ])
        );
        assert_eq!(layout.read(b"time,station,temp\n"), CsvLine::Header);
        assert_eq!(layout.read(b"\r\n"), CsvLine::Blank);
    }

    #[test]
    fn numbers_without_a_header_are_data_at_once() {
        let layout = learn("1,10\n");
        assert!(!layout.has_header() && layout.is_settled());
        assert_eq!(
            columns(&layout),
            [("v0", CsvKind::Number), ("v1", CsvKind::Number)]
        );
        // Text without a header, once the second record shows that the first is data.
        let layout = learn("2026-12-26,ok,3.5\n2026-12-27,ok,4\n");
        assert_eq!(
            columns(&layout),
            [
                ("v0", CsvKind::Text),
                ("v1", CsvKind::Text),
                ("v2", CsvKind::Number)
            ]
        );
    }

    #[test]
    fn a_first_line_of_words_waits_for_the_next() {
        let layout = learn("t,temp\n");
        assert!(!layout.is_header_known() && !layout.is_settled());
        // A column without a value yet is not settled either, but its header is known.
        let layout = learn("t,temp\n1,\n");
        assert!(layout.is_header_known() && !layout.is_settled());
        assert!(learn("t,temp\n1,\n2,20\n").is_settled());
        // A title above the table is no table.
        let layout = learn("Station north\nMeasured hourly\n");
        assert!(layout.is_header_known() && !layout.is_settled());
        let layout = learn("Station north\nt,temp\n1,20\n2,21\n");
        assert_eq!(layout.preamble(), 1);
        assert!(layout.is_settled());
    }

    #[test]
    fn what_does_not_fit_is_missing_and_marked() {
        let layout = learn("t,temp,note\n1,20,a\n");
        let repaired = |values| CsvLine::Row {
            values,
            repaired: true,
            unsettled: Vec::new(),
        };
        let one = CsvValue::Number(1.0);
        assert_eq!(
            layout.read(b"1,broken,b\n"),
            repaired(vec![one.clone(), CsvValue::Missing, text("b")])
        );
        assert_eq!(
            layout.read(b"1,inf,b\n"),
            repaired(vec![one.clone(), CsvValue::Missing, text("b")])
        );
        assert_eq!(
            layout.read(b"1\n"),
            repaired(vec![one.clone(), CsvValue::Missing, CsvValue::Missing])
        );
        assert_eq!(
            layout.read(b"1,2,c,4\n"),
            repaired(vec![one.clone(), CsvValue::Number(2.0), text("c")])
        );
        // Written as missing: nothing was changed.
        assert_eq!(
            layout.read(b"1,NA,\n"),
            row(vec![one, CsvValue::Missing, CsvValue::Missing])
        );
        assert_eq!(learn("1,2\n").read(b"t,temp\n"), CsvLine::Unreadable);
    }

    #[test]
    fn quotes_delimiters_and_line_breaks_are_the_importers() {
        let layout = learn("a;b\n\"x;y\";1\nz;2\n");
        assert_eq!(
            layout.read(b"\"say \"\"hi\"\"; now\";3\n"),
            row(vec![text("say \"hi\"; now"), CsvValue::Number(3.0)])
        );
        assert_eq!(layout.read(b"\"two\n"), CsvLine::Open);
        assert_eq!(
            layout.read(b"\"two\nlines\";4\n"),
            row(vec![text("two\nlines"), CsvValue::Number(4.0)])
        );
        for delimiter in ['\t', '|', ','] {
            let sample = "a;b\n1;2\n".replace(';', &delimiter.to_string());
            assert_eq!(columns(&learn(&sample))[1], ("b", CsvKind::Number));
        }
    }

    #[test]
    fn a_declared_decimal_comma_and_an_older_encoding() {
        let options = CsvOptions::new().with_decimal_comma();
        let layout = learn_with(b"t;temp\n1;21,5\n", &options);
        assert_eq!(
            layout.read(b"2;1.234,5\n"),
            row(vec![CsvValue::Number(2.0), CsvValue::Number(1234.5)])
        );
        // Without the option the importer keeps such a column as text, and so does this.
        assert_eq!(
            columns(&learn("t;temp\n1;21,5\n"))[1],
            ("temp", CsvKind::Text)
        );
        // "°C" in windows-1252.
        let sample = b"t,temp (\xb0C),place\n1,20,Caf\xe9\n2,21,Orl\xe9ans\n";
        let layout = learn_with(sample, &CsvOptions::new());
        assert_eq!(columns(&layout)[1].0, "temp (°C)");
        assert_eq!(
            layout.read(b"3,22,Caf\xe9\n"),
            row(vec![
                CsvValue::Number(3.0),
                CsvValue::Number(22.0),
                text("Café")
            ])
        );
        // Bytes that are not in the file's encoding.
        assert_eq!(
            learn("t,place\n1,a\n").read(b"2,Caf\xe9\n"),
            CsvLine::Unreadable
        );
    }

    #[test]
    fn f_254_a_comma_that_may_be_a_decimal_point_gives_no_number() {
        let layout = learn("t;temp\n1;1,234\n");
        assert_eq!(columns(&layout)[1], ("temp", CsvKind::Text));
        // The sample had no comma, so a later one cannot be told either.
        let layout = learn("t;temp\n1;950\n");
        assert_eq!(
            layout.read(b"2;1,234\n"),
            CsvLine::Row {
                values: vec![CsvValue::Number(2.0), CsvValue::Missing],
                repaired: true,
                unsettled: vec![1],
            }
        );
    }

    #[test]
    fn unsettled_commas_are_named_and_settled_ones_are_numbers() {
        let layout = learn("t;temp;n\n1;1,234;2\n");
        assert_eq!(layout.unsettled().collect::<Vec<_>>(), ["temp"]);
        let layout = learn("temp\tn\n950\t1\n");
        assert_eq!(layout.unsettled().count(), 0);
        let missing = |values, unsettled| CsvLine::Row {
            values,
            repaired: true,
            unsettled,
        };
        assert_eq!(
            layout.read(b"1,234\t2\n"),
            missing(vec![CsvValue::Missing, CsvValue::Number(2.0)], vec![0])
        );
        // A row of nothing else is no unreadable line: the user is told why it is empty.
        assert_eq!(
            layout.read(b"1,234\t5,678\n"),
            missing(vec![CsvValue::Missing, CsvValue::Missing], vec![0, 1])
        );
        // The value settles itself, or the sample or the options did.
        let read = |layout: &CsvLayout, line: &[u8]| match layout.read(line) {
            CsvLine::Row { values, .. } => values.into_iter().next(),
            _ => None,
        };
        let number = |value| Some(CsvValue::Number(value));
        assert_eq!(read(&layout, b"1,234,567\t2\n"), number(1_234_567.0));
        let settled = learn("temp\tn\n12.5\t1\n");
        assert_eq!(read(&settled, b"1,234\t2\n"), number(1234.0));
        for (options, expected) in [
            (CsvOptions::new().with_decimal_comma(), 1.234),
            (CsvOptions::new().with_thousands_comma(), 1234.0),
        ] {
            let layout = learn_with(b"temp\tn\n1,234\t1\n", &options);
            assert_eq!(layout.unsettled().count(), 0);
            assert_eq!(read(&layout, b"1,234\t2\n"), number(expected));
        }
        // A new header keeps what is known about its columns.
        let next = match settled.read(b"n\ttemp\tnote\n") {
            CsvLine::NewHeader(next) => Some(next),
            _ => None,
        };
        let next = next.expect("a new header");
        assert_eq!(
            next.read(b"1\t1,234\ta\n"),
            row(vec![
                CsvValue::Number(1.0),
                CsvValue::Number(1234.0),
                text("a")
            ])
        );
    }

    #[test]
    fn a_header_that_keeps_half_its_names_replaces_the_old_one() {
        let layout = learn("t,temp,note\n1,20,a\n");
        let next = match layout.read(b"note,t,humidity\n") {
            CsvLine::NewHeader(next) => Some(next),
            _ => None,
        };
        let next = next.expect("a new header");
        assert_eq!(
            columns(&next),
            [
                ("note", CsvKind::Text),
                ("t", CsvKind::Number),
                ("humidity", CsvKind::Text)
            ]
        );
        assert_eq!(next.read(b"note,t,humidity\n"), CsvLine::Header);
        // A row whose only number is broken is a row, not a header.
        assert!(matches!(
            learn("place,temp\nnorth,20\n").read(b"south,error\n"),
            CsvLine::Row { repaired: true, .. }
        ));
    }

    #[test]
    fn a_followed_file_has_the_columns_of_the_opened_one() {
        for sample in [
            "t,temp (°C),station\n0,20.5,north\n1,21,south\n",
            "x,,x\n1,2,3\n4,5,6\n",
            "Report\nday;value\nmon;1\ntue;2\n",
            "a|b\ntrue|1e3\nfalse|2\n",
        ] {
            let opened = read_bytes(
                sample.as_bytes(),
                Format::Csv,
                "t.csv",
                &ReadOptions::default(),
            )
            .unwrap();
            let schema = opened.bundle.primary().unwrap().schema().clone();
            let opened: Vec<&str> = schema.fields().iter().map(|f| f.name().as_str()).collect();
            let followed = learn(sample);
            let followed: Vec<&str> = columns(&followed).iter().map(|c| c.0).collect();
            assert_eq!(followed, opened, "{sample}");
        }
    }

    #[test]
    fn an_empty_sample_has_no_layout() {
        assert!(CsvLayout::learn(b"", &CsvOptions::new()).unwrap().is_none());
        assert!(
            CsvLayout::learn(b"\n\r\n", &CsvOptions::new())
                .unwrap()
                .is_none()
        );
    }

    proptest! {
        /// Any bytes: never a panic, always one value per column, and only finite numbers.
        #[test]
        fn any_line_fits_the_columns_or_is_refused(
            sample in proptest::collection::vec(any::<u8>(), 0..200),
            line in proptest::collection::vec(any::<u8>(), 0..80),
        ) {
            if let Ok(Some(layout)) = CsvLayout::learn(&sample, &CsvOptions::new())
                && let CsvLine::Row { values, .. } = layout.read(&line)
            {
                prop_assert_eq!(values.len(), layout.columns().len());
                for value in values {
                    if let CsvValue::Number(number) = value {
                        prop_assert!(number.is_finite());
                    }
                }
            }
        }
    }
}
