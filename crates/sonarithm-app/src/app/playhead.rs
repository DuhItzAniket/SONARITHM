// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Where the playhead is on a plot (B04-T04; ADR-0017 §6, `playhead_map`).
//!
//! The transport's position is Score time, and a plot's x axis is a field of the data. Only
//! the compile knows which row plays when: rows are placed by their rank, not by their x
//! (07 NUMISONA), so the two are not proportional and the UI cannot work one out from the
//! other. The navigation tree has the time of every point, so the answer is read from it.

use sonarithm_core::TableId;
use sonarithm_core::nav::{NavKind, NavNodeId, NavTree};

use super::{App, Open, unknown_dataset};
use crate::ipc::{IpcError, ViewRange};
use crate::views::Played;

impl App {
    /// `playhead_map`: the Score time and the `x` value of the points that play, in time
    /// order, for the series that plays `y`, else the first that is heard.
    ///
    /// Empty when nothing of `dataset` plays: the Score is of other data, every series of it
    /// is filtered out, `x` is not a number or a date, or a live stream is or was heard since
    /// the last compile. The plot then shows no playhead, rather than a wrong one.
    ///
    /// # Errors
    ///
    /// `SNR-APP-002` for a dataset that is not open, and the data layer's errors for an
    /// unknown field, a range that is not one or a width of zero.
    pub(super) fn playhead_map(
        &self,
        dataset: &str,
        x: &str,
        y: &str,
        range: Option<ViewRange>,
        px_width: u32,
    ) -> Result<Vec<u8>, IpcError> {
        let (open, table) = self
            .datasets
            .values()
            .find(|open| open.summary.id == dataset)
            .and_then(|open| Some((open, open.bundle.primary()?)))
            .ok_or_else(|| unknown_dataset(dataset))?;
        let tree = self
            .compiled
            .as_ref()
            .filter(|_| !self.live_heard)
            .and_then(sonarithm::Compiled::nav);
        let played = tree.map_or_else(Vec::new, |tree| self.played(tree, open, table.id(), y));
        crate::views::playhead(table, x, range, px_width, played)
    }

    /// When the rows of `table` play in the series of `y`, else in the first series that is
    /// heard; none when no such series reads `table`.
    fn played(&self, tree: &NavTree, open: &Open, table: TableId, y: &str) -> Vec<Played> {
        let mut first = None;
        for (id, node) in tree.iter() {
            let NavKind::Series(series) = &node.kind else {
                continue;
            };
            if self.cursor.excluded.contains(&id) {
                continue;
            }
            let of_y = series.field.as_deref() == Some(y);
            if !of_y && first.is_some() {
                continue;
            }
            let points = played_points(tree, id, open, table);
            if points.is_empty() {
                continue;
            }
            if of_y {
                return points;
            }
            first = Some(points);
        }
        first.unwrap_or_default()
    }
}

/// The points of `series` that play, with their rows of `table` as it is now: a chart
/// corrected since the compile has its points on other rows (F-246), and one deleted has none.
fn played_points(tree: &NavTree, series: NavNodeId, open: &Open, table: TableId) -> Vec<Played> {
    tree.points(series)
        .into_iter()
        .filter_map(|id| match &tree.node(id)?.kind {
            NavKind::Point(point) if point.row.table == table => Some(Played {
                t: point.t?.0,
                row: open.row_now(point.row.row)?,
            }),
            _ => None,
        })
        .collect()
}
