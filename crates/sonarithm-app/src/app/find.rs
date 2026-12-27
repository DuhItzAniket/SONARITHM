// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Finding a cell of the data table (`table_find`; keyboard §5.18, ADR-0017 "Finding a
//! cell").
//!
//! A search reads a whole table, so it runs without the app: [`App::table_search`] takes the
//! table, which shares its data, and a host releases its lock before [`TableSearch::run`].
//! No other command waits for a search then, "stop all audio" least of all (A11Y-15).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use sonarithm_data::Table;
use sonarithm_data::find::{Cell, CellQuery, Decimal, find_cell};
use sonarithm_data::view::PageSort;

use super::App;
use crate::codes;
use crate::ipc::{FoundCell, IpcError, Reply, Request, TableQuery};

/// The longest text a search takes, in characters.
const TEXT_MAX: usize = 256;

/// Lets one search run at a time: the newest. An older one that still runs ends before its
/// next chunk of rows.
#[derive(Debug, Default)]
pub(super) struct Finder {
    /// The number of the newest search.
    newest: Arc<AtomicU64>,
    /// Held by the search that runs.
    turn: Arc<Mutex<()>>,
}

/// A search in a table, ready to run without the [`App`] it came from.
#[derive(Debug)]
pub struct TableSearch {
    table: Table,
    query: CellQuery,
    field: Option<String>,
    sort: Option<PageSort>,
    from: Option<Cell>,
    backward: bool,
    /// This search's number: it is the newest while `newest` holds the same.
    number: u64,
    newest: Arc<AtomicU64>,
    turn: Arc<Mutex<()>>,
}

impl App {
    /// Takes what a [`Request::TableFind`] needs, so that a host can release its lock on the
    /// app before the search. It ends any search that is still running.
    ///
    /// # Errors
    ///
    /// `SNR-APP-002` for a dataset that is not open, `SNR-APP-105` for a text that is too
    /// long, and `SNR-APP-009` for a `number` that is not plain decimal text or for another
    /// request.
    pub fn table_search(&self, request: Request) -> Result<TableSearch, IpcError> {
        let Request::TableFind {
            dataset,
            query,
            field,
            sort,
            from,
            backward,
        } = request
        else {
            return Err(IpcError::new(
                &codes::BAD_REQUEST,
                format!("{} is not a search in a table.", request.name()),
            ));
        };
        let table = self.table(&dataset)?;
        let query = cell_query(query)?;
        Ok(TableSearch {
            table,
            query,
            field,
            sort: sort.map(|sort| PageSort::new(sort.field, sort.descending)),
            from: from.map(|cell| Cell {
                row: cell.row,
                column: cell.column,
            }),
            backward,
            number: self.finder.newest.fetch_add(1, Ordering::Relaxed) + 1,
            newest: Arc::clone(&self.finder.newest),
            turn: Arc::clone(&self.finder.turn),
        })
    }
}

impl TableSearch {
    /// Searches the table: [`Reply::TableMatch`].
    ///
    /// # Errors
    ///
    /// `SNR-APP-106` when a newer search has been asked for, `SNR-DATA-050` for a field the
    /// table does not have and `SNR-DATA-051` for an order it cannot have.
    pub fn run(self) -> Result<Reply, IpcError> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let matches = find_cell(
            &self.table,
            &self.query,
            self.field.as_deref(),
            self.sort.as_ref(),
            self.from,
            self.backward,
            &|| self.newest.load(Ordering::Relaxed) == self.number,
        )
        .map_err(|err| IpcError::from_diagnostic(&err.to_diagnostic()))?
        .ok_or_else(|| {
            IpcError::new(
                &codes::FIND_REPLACED,
                "A newer search has taken the place of this one.",
            )
        })?;
        Ok(Reply::TableMatch {
            found: matches.found.map(|found| FoundCell {
                position: found.position,
                field: found.field,
                index: found.index,
                wrapped: found.wrapped,
            }),
            matches: matches.total,
        })
    }
}

/// The query for the data layer, its text and its number checked.
fn cell_query(query: TableQuery) -> Result<CellQuery, IpcError> {
    let TableQuery {
        text,
        number,
        truth,
        missing,
    } = query;
    let too_long = |text: &str| text.chars().nth(TEXT_MAX).is_some();
    if too_long(&text) || number.as_deref().is_some_and(too_long) {
        return Err(IpcError::new(
            &codes::FIND_TEXT,
            format!("The text to find is longer than {TEXT_MAX} characters."),
        ));
    }
    let number = number
        .map(|number| {
            Decimal::parse(&number).ok_or_else(|| {
                IpcError::new(
                    &codes::BAD_REQUEST,
                    "`number` must be plain decimal text, such as -1234.5.",
                )
            })
        })
        .transpose()?;
    Ok(CellQuery {
        text,
        number,
        truth,
        missing,
    })
}
