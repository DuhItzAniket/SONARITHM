// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Finding a cell of a table for the data table's search (keyboard §5.18, ADR-0017 "Finding
//! a cell"): the next or previous one that matches, in the order a page shows the rows, and
//! how many match.
//!
//! A cell matches by what a page of [`crate::view`] holds for it, so the search finds what
//! the table shows. The columns are read one at a time, in chunks, and a search can be
//! stopped between two chunks.

use std::cmp::Ordering;

use arrow_array::{Array as _, BooleanArray};

use crate::error::DataError;
use crate::provenance::{CONF_COLUMN, PROV_COLUMN};
use crate::table::Table;
use crate::view::{PageSort, PageValues, RowOrder, row_order, values};

/// The rows read at a time.
const CHUNK: usize = 10_000;

/// Half of the sixth decimal, the precision a page's floats are shown with, and a hair more
/// for a value exactly between two.
const HALF_SHOWN: f64 = 5.000_001e-7;

/// A number to find, read from plain decimal text: digits, with a minus sign or a fraction
/// if it has them.
#[derive(Clone, Debug, PartialEq)]
pub struct Decimal {
    /// What a float cell is compared with.
    float: f64,
    /// What an integer cell is compared with: `None` for a number with a fraction, or
    /// beyond 64 bits. Kept apart, because an `f64` cannot hold every 64-bit integer.
    integer: Option<i64>,
    /// What a number that a page has as text is compared with, every digit of it.
    text: String,
}

/// The parts of plain decimal text that make its value: its sign, and its digits before and
/// after the point without the zeros that change nothing. `-0` is zero.
fn parts(text: &str) -> (bool, &str, &str) {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let (whole, fraction) = (
        whole.trim_start_matches('0'),
        fraction.trim_end_matches('0'),
    );
    let zero = whole.is_empty() && fraction.is_empty();
    (text.starts_with('-') && !zero, whole, fraction)
}

impl Decimal {
    /// Reads `-1234.5`, `28` or `-0`; `None` for anything else, such as `1e3`, `+5` or `5.`.
    /// `-0` is zero, and `5.0` is also the integer 5.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let unsigned = text.strip_prefix('-').unwrap_or(text);
        let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, "0"));
        let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        if !digits(whole) || !digits(fraction) {
            return None;
        }
        let integer = if fraction.bytes().all(|b| b == b'0') {
            text.split('.').next().and_then(|whole| whole.parse().ok())
        } else {
            None
        };
        Some(Self {
            float: text.parse().ok()?,
            integer,
            text: text.to_owned(),
        })
    }
}

/// What to find. A cell matches if any part does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CellQuery {
    /// Text and dates match when they contain this, ignoring case. Blank text finds nothing,
    /// whatever the other parts are.
    pub text: String,
    /// Integers and decimals match when they are equal, in every digit; floats when they are
    /// shown the same (six decimals).
    pub number: Option<Decimal>,
    /// Booleans match when they are equal.
    pub truth: Option<bool>,
    /// Whether missing values match. A value that the table cannot show is not missing
    /// (F-330).
    pub missing: bool,
}

/// A cell as the table shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    /// The row's index in the table, whatever the order.
    pub row: u64,
    /// 0 is the row number, 1 to n the fields, n + 1 the provenance.
    pub column: u32,
}

/// The cell a search goes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The row's place in the order shown, from 0.
    pub position: u64,
    /// The field.
    pub field: String,
    /// The match's number in the order shown, from 1.
    pub index: u64,
    /// Whether the search went on from the other end of the table.
    pub wrapped: bool,
}

/// What a search found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Matches {
    /// The next match, if there is any.
    pub found: Option<Found>,
    /// How many cells match.
    pub total: u64,
}

/// A row and a column number.
type Place = (usize, u32);

/// Finds the next cell of `table` that matches `query`, or with `backward` the previous one.
///
/// The cells are in the order shown: the rows by `sort` as [`crate::view::table_page`] has
/// them, then the fields. The search starts after `from` and goes on from the other end;
/// `from` itself comes last, so a single match is found again, `wrapped`. Without `from`, or
/// when the table no longer has its row, the search starts at the first cell (the last one
/// with `backward`). With `field`, only that field is searched. The provenance columns never
/// are.
///
/// `go_on` is asked again and again, at least once for each chunk of the work; `None` when it
/// says no.
///
/// # Errors
///
/// [`DataError::UnknownField`] for a `field` or a sort field the table does not have, and
/// [`DataError::FieldTypeMismatch`] for a sort field that cannot be ordered.
pub fn find_cell(
    table: &Table,
    query: &CellQuery,
    field: Option<&str>,
    sort: Option<&PageSort>,
    from: Option<Cell>,
    backward: bool,
    go_on: &dyn Fn() -> bool,
) -> Result<Option<Matches>, DataError> {
    let rows = usize::try_from(table.num_rows()).unwrap_or(usize::MAX);
    let order: RowOrder = match sort {
        Some(sort) => row_order(table, sort)?,
        None => Box::new(|a, b| a.cmp(&b)),
    };
    let schema = table.schema();
    let shown = schema
        .fields()
        .iter()
        .map(|field| field.name().as_str())
        .filter(|name| *name != PROV_COLUMN && *name != CONF_COLUMN);
    let mut searched: Vec<(u32, &str)> = (1_u32..).zip(shown).collect();
    if let Some(field) = field {
        searched.retain(|(_, name)| *name == field);
        if searched.is_empty() {
            return Err(DataError::UnknownField {
                table: table.name().to_owned(),
                field: field.to_owned(),
            });
        }
    }
    if query.text.trim().is_empty() {
        return Ok(Some(Matches::default()));
    }

    let Some(hits) = hits(table, query, searched, go_on)? else {
        return Ok(None);
    };

    let compare = |a: Place, b: Place| order(a.0, b.0).then(a.1.cmp(&b.1));
    // Whether `a` comes before `b` on the way the search goes.
    let sooner = |a: Place, b: Place| {
        let (a, b) = if backward { (b, a) } else { (a, b) };
        compare(a, b) == Ordering::Less
    };
    let from: Option<Place> = from.and_then(|cell| {
        let row = usize::try_from(cell.row).ok().filter(|row| *row < rows)?;
        Some((row, cell.column))
    });
    let places = || {
        hits.iter().flat_map(|(number, name, marks)| {
            marks
                .values()
                .set_indices()
                .map(move |row| ((row, *number), *name))
        })
    };
    let mut total = 0_u64;
    // The first match of all, and the first one after `from`.
    let mut first: Option<(Place, &str)> = None;
    let mut next: Option<(Place, &str)> = None;
    for (step, (place, name)) in places().enumerate() {
        if step.is_multiple_of(CHUNK) && !go_on() {
            return Ok(None);
        }
        total += 1;
        if first.is_none_or(|(best, _)| sooner(place, best)) {
            first = Some((place, name));
        }
        if from.is_none_or(|from| sooner(from, place))
            && next.is_none_or(|(best, _)| sooner(place, best))
        {
            next = Some((place, name));
        }
    }
    let Some((place, name)) = next.or(first) else {
        return Ok(Some(Matches::default()));
    };
    let rows_before = (0..rows).map(|row| order(row, place.0) == Ordering::Less);
    let matches_before = places().map(|(other, _)| compare(other, place) == Ordering::Less);
    let (Some(position), Some(before)) = (count(rows_before, go_on), count(matches_before, go_on))
    else {
        return Ok(None);
    };
    Ok(Some(Matches {
        found: Some(Found {
            position,
            field: name.to_owned(),
            index: before + 1,
            wrapped: next.is_none(),
        }),
        total,
    }))
}

/// How many of `items` are true; `None` when `go_on` says no.
fn count(items: impl Iterator<Item = bool>, go_on: &dyn Fn() -> bool) -> Option<u64> {
    let mut count = 0_u64;
    for (step, counted) in items.enumerate() {
        if step.is_multiple_of(CHUNK) && !go_on() {
            return None;
        }
        count += u64::from(counted);
    }
    Some(count)
}

/// `text` without its case. The capital sigma has two small letters, one of them for the end
/// of a word only, so they count as one: a part of a word matches as it does in the word.
fn folded(text: &str) -> String {
    let lower = text.to_lowercase();
    if lower.contains('ς') {
        lower.replace('ς', "σ")
    } else {
        lower
    }
}

/// A searched column: its number, its field and which of its rows match.
type Hits<'t> = (u32, &'t str, BooleanArray);

/// Which rows match in each of the columns `searched`; `None` when `go_on` says no.
fn hits<'t>(
    table: &Table,
    query: &CellQuery,
    searched: Vec<(u32, &'t str)>,
    go_on: &dyn Fn() -> bool,
) -> Result<Option<Vec<Hits<'t>>>, DataError> {
    let rows = usize::try_from(table.num_rows()).unwrap_or(usize::MAX);
    let text = folded(&query.text);
    let mut hits = Vec::with_capacity(searched.len());
    for (number, name) in searched {
        let column = table.column(name)?;
        let mut marks = Vec::with_capacity(rows);
        for start in (0..rows).step_by(CHUNK) {
            if !go_on() {
                return Ok(None);
            }
            let length = CHUNK.min(rows - start);
            let every: Vec<u64> = (0..length as u64).collect();
            let page = values(&column.slice(start, length), &every);
            mark(query, &text, &page, &mut marks);
            // A type that is not searched has no marks: none of its cells match.
            marks.resize(start + length, false);
        }
        hits.push((number, name, BooleanArray::from(marks)));
    }
    Ok(Some(hits))
}

/// Appends to `marks` whether each cell of `page` matches; `text` is the query's, [`folded`].
fn mark(query: &CellQuery, text: &str, page: &PageValues, marks: &mut Vec<bool>) {
    match page {
        PageValues::F64(cells) => marks.extend(cells.iter().map(|cell| {
            cell.map_or(query.missing, |value| {
                query
                    .number
                    .as_ref()
                    .is_some_and(|number| (value - number.float).abs() <= HALF_SHOWN)
            })
        })),
        PageValues::I64(cells) => marks.extend(cells.iter().map(|cell| {
            cell.map_or(query.missing, |value| {
                query.number.as_ref().and_then(|number| number.integer) == Some(value)
            })
        })),
        PageValues::Number(cells) => {
            let wanted = query.number.as_ref().map(|number| parts(&number.text));
            marks.extend(cells.iter().map(|cell| {
                cell.as_ref()
                    .map_or(query.missing, |value| wanted == Some(parts(value)))
            }));
        }
        PageValues::NotShown(_, there) => {
            marks.extend(there.iter().map(|there| !there && query.missing));
        }
        PageValues::Text(cells) => marks.extend(cells.iter().map(|cell| {
            cell.as_ref()
                .map_or(query.missing, |value| folded(value).contains(text))
        })),
        PageValues::Bool(cells) => marks.extend(
            cells
                .iter()
                .map(|cell| cell.map_or(query.missing, |value| query.truth == Some(value))),
        ),
        // The provenance columns are not searched.
        PageValues::Provenance(_) | PageValues::Confidence(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use arrow_array::{
        ArrayRef, BinaryArray, Date32Array, Decimal128Array, DurationSecondArray, Float64Array,
        Int64Array, RecordBatch, StringArray, UInt64Array,
    };
    use proptest::prelude::*;
    use sonarithm_core::TableId;

    use super::*;
    use crate::view::table_page;

    const ALWAYS: &dyn Fn() -> bool = &|| true;

    fn col(array: impl arrow_array::Array + 'static) -> ArrayRef {
        Arc::new(array)
    }

    fn table(columns: Vec<(&str, ArrayRef)>) -> Table {
        let batch = RecordBatch::try_from_iter_with_nullable(
            columns
                .into_iter()
                .map(|(name, column)| (name, column, true)),
        )
        .unwrap();
        Table::from_batch(TableId(1), "t", batch)
    }

    fn text(text: &str) -> CellQuery {
        CellQuery {
            text: text.to_owned(),
            number: Decimal::parse(text),
            ..CellQuery::default()
        }
    }

    /// The first match of `query` and how many there are.
    fn search(table: &Table, query: &CellQuery) -> (Option<(u64, String)>, u64) {
        let matches = find_cell(table, query, None, None, None, false, ALWAYS)
            .unwrap()
            .unwrap();
        (matches.found.map(|f| (f.position, f.field)), matches.total)
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "compared with what `search` returns"
    )]
    fn at(position: u64, field: &str) -> Option<(u64, String)> {
        Some((position, field.to_owned()))
    }

    #[test]
    fn a_plain_decimal_is_read_and_nothing_else() {
        for ok in ["0", "-0", "28", "-1234.5", "5.0", "007"] {
            assert!(Decimal::parse(ok).is_some(), "{ok}");
        }
        for bad in [
            "", "-", "+5", "1e3", "5.", ".5", "1,234", " 5", "NaN", "inf", "--5", "1.2.3",
        ] {
            assert_eq!(Decimal::parse(bad), None, "{bad}");
        }
        assert_eq!(Decimal::parse("-0").unwrap().integer, Some(0));
        assert_eq!(Decimal::parse("5.0").unwrap().integer, Some(5));
        assert_eq!(Decimal::parse("5.1").unwrap().integer, None);
        assert_eq!(Decimal::parse("9223372036854775808").unwrap().integer, None);
    }

    /// 2^53 + 1 has no `f64` of its own.
    #[test]
    fn integers_beyond_a_float_are_told_apart() {
        let ids = table(vec![(
            "id",
            col(Int64Array::from(vec![
                9_007_199_254_740_992,
                9_007_199_254_740_993,
            ])),
        )]);
        assert_eq!(search(&ids, &text("9007199254740993")), (at(1, "id"), 1));
        assert_eq!(search(&ids, &text("9007199254740992")), (at(0, "id"), 1));
        assert_eq!(search(&ids, &text("9007199254740992.5")), (None, 0));
    }

    /// A float matches when the table shows the number typed: six decimals.
    #[test]
    fn floats_match_as_they_are_shown() {
        let values = table(vec![(
            "v",
            col(Float64Array::from(vec![
                Some(28.7),
                Some(-0.0),
                Some(0.000_000_1),
                Some(0.123_456_7),
                None,
                Some(f64::NAN),
                Some(f64::INFINITY),
                Some(28.700_002),
            ])),
        )]);
        assert_eq!(search(&values, &text("28.7")), (at(0, "v"), 1));
        assert_eq!(search(&values, &text("28.70")), (at(0, "v"), 1));
        // Both are shown as 0.
        assert_eq!(search(&values, &text("0")), (at(1, "v"), 2));
        assert_eq!(search(&values, &text("-0")), (at(1, "v"), 2));
        // The value itself, and as it is shown.
        assert_eq!(search(&values, &text("0.1234567")), (at(3, "v"), 1));
        assert_eq!(search(&values, &text("0.123457")), (at(3, "v"), 1));
        assert_eq!(search(&values, &text("0.123456")), (None, 0));
        // A part of a number is not the number.
        assert_eq!(search(&values, &text("28")), (None, 0));
        // A value exactly between two shown ones is found by both.
        let tie = table(vec![("v", col(Float64Array::from(vec![0.123_456_5])))]);
        assert_eq!(search(&tie, &text("0.123456")).1, 1);
        assert_eq!(search(&tie, &text("0.123457")).1, 1);
    }

    /// F-330: a decimal is found by its value, whatever zeros either of them has, and what a
    /// cell cannot show is not found as missing.
    #[test]
    fn f_330_decimals_match_exactly_and_what_is_not_shown_is_not_missing() {
        let decimals = Decimal128Array::from(vec![Some(123_450), Some(-5), None, Some(0)])
            .with_precision_and_scale(38, 2)
            .unwrap();
        let typed = table(vec![
            ("price", col(decimals)),
            (
                "raw",
                col(BinaryArray::from_opt_vec(vec![
                    Some(b"ab"),
                    Some(b"c"),
                    None,
                    Some(b"d"),
                ])),
            ),
        ]);
        for shown in ["1234.5", "1234.50", "1234.500"] {
            assert_eq!(search(&typed, &text(shown)), (at(0, "price"), 1), "{shown}");
        }
        for other in ["1234", "1234.51", "1234.5000001", "-1234.5", "5", "0.5"] {
            assert_eq!(search(&typed, &text(other)), (None, 0), "{other}");
        }
        assert_eq!(search(&typed, &text("-0.05")), (at(1, "price"), 1));
        assert_eq!(search(&typed, &text("-0")), (at(3, "price"), 1));
        let missing = CellQuery {
            missing: true,
            ..text("no value")
        };
        assert_eq!(search(&typed, &missing), (at(2, "price"), 2));
    }

    #[test]
    fn every_column_type_is_searched_as_a_page_shows_it() {
        let every = table(vec![
            (
                "name",
                col(StringArray::from(vec![Some("Ärger"), Some("no"), None])),
            ),
            (
                "ok",
                col(BooleanArray::from(vec![Some(true), Some(false), None])),
            ),
            // 2022-01-08 and 2022-01-09.
            (
                "day",
                col(Date32Array::from(vec![Some(19_000), Some(19_001), None])),
            ),
            (
                "long",
                col(DurationSecondArray::from(vec![Some(90), None, Some(5)])),
            ),
            (
                "big",
                col(UInt64Array::from(vec![Some(7), Some(u64::MAX), Some(8)])),
            ),
        ]);
        assert_eq!(search(&every, &text("ärg")), (at(0, "name"), 1));
        assert_eq!(search(&every, &text("2022-01")), (at(0, "day"), 2));
        assert_eq!(search(&every, &text("90")), (at(0, "long"), 1));
        assert_eq!(search(&every, &text("8")), (at(0, "day"), 2));
        // "no" as the text and as the word for false, by either.
        let no = CellQuery {
            truth: Some(false),
            ..text("no")
        };
        assert_eq!(search(&every, &no), (at(1, "name"), 2));
        let missing = CellQuery {
            missing: true,
            ..text("no value")
        };
        assert_eq!(search(&every, &missing), (at(1, "long"), 4));
        // Beyond 64 signed bits, every digit counts.
        let most = text("18446744073709551615");
        assert_eq!(search(&every, &most), (at(1, "big"), 1));
        assert_eq!(search(&every, &text("18446744073709551614")).1, 0);
        // Blank text finds nothing, though every text contains it.
        for blank in ["", "  "] {
            let query = CellQuery {
                missing: true,
                ..text(blank)
            };
            assert_eq!(search(&every, &query), (None, 0));
        }
    }

    /// AGENTS.md rule 7 stays with the table: what it shows as provenance has no field name.
    #[test]
    fn the_provenance_columns_are_not_searched() {
        let estimated = table(vec![
            ("v", col(Float64Array::from(vec![1.0, 2.0]))),
            (
                PROV_COLUMN,
                col(StringArray::from(vec!["exact", "cv_estimate"])),
            ),
            (
                CONF_COLUMN,
                col(arrow_array::Float32Array::from(vec![None, Some(1.0)])),
            ),
        ]);
        assert_eq!(search(&estimated, &text("exact")), (None, 0));
        assert_eq!(search(&estimated, &text("1")), (at(0, "v"), 1));
        for field in [PROV_COLUMN, "w"] {
            assert!(matches!(
                find_cell(
                    &estimated,
                    &text("1"),
                    Some(field),
                    None,
                    None,
                    false,
                    ALWAYS
                ),
                Err(DataError::UnknownField { .. })
            ));
        }
    }

    #[test]
    fn a_search_goes_on_from_its_cell_and_around() {
        let grid = table(vec![
            ("a", col(StringArray::from(vec!["x", "-", "x"]))),
            ("b", col(StringArray::from(vec!["x", "x", "-"]))),
        ]);
        let go = |from: Option<(u64, u32)>, backward: bool, field: Option<&str>| {
            let from = from.map(|(row, column)| Cell { row, column });
            let found = find_cell(&grid, &text("x"), field, None, from, backward, ALWAYS)
                .unwrap()
                .unwrap()
                .found
                .unwrap();
            (found.position, found.field, found.index, found.wrapped)
        };
        let to = |position: u64, field: &str, index: u64, wrapped: bool| {
            (position, field.to_owned(), index, wrapped)
        };
        assert_eq!(go(None, false, None), to(0, "a", 1, false));
        assert_eq!(go(None, true, None), to(2, "a", 4, false));
        // From the row number, a field and the column after the last field.
        assert_eq!(go(Some((0, 0)), false, None), to(0, "a", 1, false));
        assert_eq!(go(Some((0, 1)), false, None), to(0, "b", 2, false));
        assert_eq!(go(Some((0, 3)), false, None), to(1, "b", 3, false));
        assert_eq!(go(Some((0, 3)), true, None), to(0, "b", 2, false));
        assert_eq!(go(Some((2, 1)), false, None), to(0, "a", 1, true));
        assert_eq!(go(Some((0, 1)), true, None), to(2, "a", 4, true));
        // One field: the cell it starts from can be in another one.
        assert_eq!(go(Some((0, 2)), false, Some("a")), to(2, "a", 2, false));
        assert_eq!(go(Some((1, 2)), false, Some("b")), to(0, "b", 1, true));
        // A row that is gone.
        assert_eq!(go(Some((9, 1)), false, None), to(0, "a", 1, false));
        // A single match is found again.
        let one = table(vec![("a", col(StringArray::from(vec!["x"])))]);
        let from = Some(Cell { row: 0, column: 1 });
        let again = find_cell(&one, &text("x"), None, None, from, false, ALWAYS)
            .unwrap()
            .unwrap();
        assert_eq!(again.total, 1);
        assert!(again.found.unwrap().wrapped);
    }

    /// While the columns are read, while the matches are compared, and while the rows and the
    /// matches before the found one are counted.
    #[test]
    fn a_search_stops_in_any_part_when_it_is_told_to() {
        let one = table(vec![("a", col(StringArray::from(vec!["x"])))]);
        for part in 0..=4 {
            let asked = std::cell::Cell::new(0);
            let go_on = || {
                asked.set(asked.get() + 1);
                asked.get() <= part
            };
            let ended = find_cell(&one, &text("x"), None, None, None, false, &go_on).unwrap();
            assert_eq!(ended.is_some(), part == 4, "{part}");
        }
    }

    /// The last letter of a word in capitals: `ΟΔΟΣ` alone is `οδος`, and `ΟΔΟΣΙ` is `οδοσι`.
    #[test]
    fn a_greek_word_is_found_by_its_start() {
        let greek = table(vec![("a", col(StringArray::from(vec!["ΟΔΟΣΙ", "οδος"])))]);
        for part in ["ΟΔΟΣ", "οδος", "οδοσ"] {
            assert_eq!(search(&greek, &text(part)).1, 2, "{part}");
        }
    }

    #[test]
    fn a_table_longer_than_a_chunk_is_searched_to_its_end() {
        let last = CHUNK * 2 + 1;
        let values: Vec<i64> = (0..=last).map(|i| i64::try_from(i).unwrap()).collect();
        let long = table(vec![("n", col(Int64Array::from(values)))]);
        assert_eq!(
            search(&long, &text(&last.to_string())),
            (at(last as u64, "n"), 1)
        );
        let empty = table(vec![("n", col(Int64Array::from(Vec::<i64>::new())))]);
        assert_eq!(search(&empty, &text("1")), (None, 0));
    }

    proptest! {
        /// Stepping through every match of a sorted table visits the cells of `table_page` in
        /// its order: ascending, descending, with ties and missing values.
        #[test]
        fn the_matches_come_in_the_order_of_a_page(
            keys in proptest::collection::vec(proptest::option::of(0_i64..4), 1..40),
            sorted in proptest::option::of(any::<bool>()),
            backward in any::<bool>(),
        ) {
            let marks: Vec<&str> = keys
                .iter()
                .enumerate()
                .map(|(i, _)| if i % 3 == 0 { "x" } else { "-" })
                .collect();
            let table = table(vec![
                ("key", col(Int64Array::from(keys))),
                ("mark", col(StringArray::from(marks))),
            ]);
            let sort = sorted.map(|descending| PageSort::new("key", descending));
            let page = table_page(&table, 0, 100, sort.as_ref()).unwrap();
            let mut expected: Vec<(u64, u64)> = page
                .rows
                .iter()
                .zip(0_u64..)
                .filter(|(row, _)| *row % 3 == 0)
                .map(|(&row, position)| (row, position))
                .collect();
            if backward {
                expected.reverse();
            }
            let total = expected.len() as u64;
            let mut from = None;
            for (step, (row, position)) in (1_u64..).zip(expected) {
                let matches =
                    find_cell(&table, &text("x"), None, sort.as_ref(), from, backward, ALWAYS)
                        .unwrap()
                        .unwrap();
                let index = if backward { total + 1 - step } else { step };
                prop_assert_eq!(matches.total, total);
                prop_assert_eq!(
                    matches.found,
                    Some(Found { position, field: "mark".into(), index, wrapped: false })
                );
                from = Some(Cell { row, column: 2 });
            }
        }
    }
}
