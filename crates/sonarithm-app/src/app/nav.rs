// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The chart explorer's verbs on the one cursor (B03-T09; ADR-0017 "Navigation";
//! keyboard-and-navigation §4 and §6).
//!
//! `nav_move` and `nav_where` read and move the cursor of `cursor_set`, never a second one
//! (A11Y-10). The cursor model keeps AUDAXIS's cursor beside the row: a verb moves the
//! node, and the row follows it (a point's own row, or the series' point nearest the
//! cursor's x), so the table and the plot follow the explorer as the explorer follows them.
//! The outcome is announced on the `announcements` channel and nowhere else, so nothing is
//! spoken twice (ADR-0017 "Cursor", INFER, OD-30).
//!
//! A filter takes its series out of playback and view (keyboard §3, the Filters row): the
//! transport plays a copy of the compiled Score without that series' track. Exports still
//! render the whole Score, because the filter is session state, not part of the spec.

use std::collections::BTreeSet;
use std::sync::Arc;

use sonarithm::query::{self, Statistic};
use sonarithm_audaxis::announce::{Announcement, Composer, Query};
use sonarithm_audaxis::nav::{Cursor, Edge, Invalid, Landmark, Outcome, Verb, XTarget};
use sonarithm_core::nav::{NavKind, NavNodeId, NavTree};
use sonarithm_core::{Score, TrackId};

use super::App;
use super::cursor::CursorAt;
use crate::codes;
use crate::ipc::{
    CursorOrigin, IpcError, NavLandmark, NavOutcome, NavQuery, NavResult, NavSpan, NavVerb, NavX,
    Reply,
};
use crate::transport::Place;

/// What a verb changed, worked out while the tree is borrowed.
struct Step {
    outcome: Outcome,
    row: RowStep,
    excluded_changed: bool,
    announcement: Option<sonarithm_audaxis::announce::Announcement>,
    highlight: Option<NavSpan>,
}

/// Where a verb takes the cursor's row.
enum RowStep {
    /// An axis, an insight or a filter: the row stays.
    Keep,
    /// A point of the compiled Score, or the one a series or a segment stands for.
    To(CursorAt),
    /// A point deleted since the Score was compiled: it has no row, so there is none, rather
    /// than a neighbour's (F-246).
    Gone,
}

impl App {
    /// `nav_move`: applies an explorer verb to the one cursor, moves the row with it,
    /// announces the outcome and sends the `cursor` event with origin `nav`.
    ///
    /// # Errors
    ///
    /// `SNR-APP-090` when no compiled Score has a navigation tree.
    pub(super) fn nav_move(&mut self, verb: &NavVerb) -> Result<Reply, IpcError> {
        if self.live.is_some() {
            return Ok(self.refuse_move_while_live());
        }
        let verb = to_verb(verb);
        let settings = self.composer_settings();
        let tree = self
            .compiled
            .as_ref()
            .and_then(sonarithm::Compiled::nav)
            .ok_or_else(no_tree)?;
        let mut cursor = self.cursor.nav.take().unwrap_or_else(|| {
            let mut cursor = Cursor::new();
            cursor.set_excluded(self.cursor.excluded.iter().copied());
            cursor
        });
        let before: BTreeSet<NavNodeId> = cursor.excluded().collect();
        let outcome = cursor.apply(tree, &verb);
        let excluded: BTreeSet<NavNodeId> = cursor.excluded().collect();
        let row = row_after(tree, &cursor)
            .and_then(|(table, row)| {
                let open = self.datasets.values().find(|open| {
                    open.bundle.primary().map(sonarithm_data::Table::id) == Some(table)
                })?;
                Some(open.row_now(row).map_or(RowStep::Gone, |row| {
                    RowStep::To(CursorAt {
                        dataset: open.summary.id.clone(),
                        row,
                    })
                }))
            })
            .unwrap_or(RowStep::Keep);
        let mut memory = self.cursor.memory.clone();
        let announcement = self.localizer.as_ref().and_then(|localizer| {
            let mut composer = Composer::with_memory(localizer, settings, memory.clone());
            let announcement = composer.outcome(tree, &cursor, &outcome).ok();
            memory = composer.memory();
            announcement
        });
        let highlight = tree
            .node(cursor.node())
            .and_then(|node| node.span)
            .map(|span| NavSpan {
                start: span.start,
                end: span.end,
            });
        let step = Step {
            outcome,
            row,
            excluded_changed: excluded != before,
            announcement,
            highlight,
        };
        self.cursor.memory = memory;
        self.cursor.excluded = excluded;
        self.cursor.nav = Some(cursor);
        Ok(self.finish_move(step))
    }

    /// Says that the explorer cannot be used while a live stream is heard; whether it did.
    fn say_not_while_live(&self) -> bool {
        let text = self.localizer.as_ref().and_then(|localizer| {
            localizer
                .format("announce-explorer-live", &sonarithm_i18n::Args::new())
                .ok()
        });
        let Some(text) = text else { return false };
        let mut announcement = Announcement::status(text.clone(), text);
        // Something was refused, so it is said at once, over the sound; a response would pause it.
        announcement.error = true;
        announcement.earcon = Some(sonarithm_audaxis::earcons::EarconId::Invalid);
        self.transport.announce(announcement);
        true
    }

    /// The reply to an explorer move while a live stream is heard: invalid, with the reason
    /// announced and `E-INVALID`. The tree is that of the Score before, whose values are not
    /// what is heard, and a filter could not change without ending the sound.
    fn refuse_move_while_live(&mut self) -> Reply {
        let announced = self.say_not_while_live();
        let cursor = self.send_cursor(Some(CursorOrigin::Nav), true);
        Reply::Nav(NavResult {
            cursor,
            outcome: NavOutcome::Invalid,
            edge: None,
            reason: Some("liveMonitoring".to_owned()),
            included: None,
            earcon: Some(
                sonarithm_audaxis::earcons::EarconId::Invalid
                    .id()
                    .to_owned(),
            ),
            highlight: None,
            // A refused move stays where it was, so no cue plays.
            cue: false,
            announced,
        })
    }

    /// Stores the row, reloads playback after a toggle, announces and replies.
    fn finish_move(&mut self, step: Step) -> Reply {
        match step.row {
            RowStep::Keep => {}
            RowStep::To(at) => self.cursor.at = Some(at),
            RowStep::Gone => self.cursor.at = None,
        }
        // Loading the filtered Score pauses playback, which never continues on its own
        // (A11Y-15): the listener resumes it.
        if step.excluded_changed {
            self.load_playback(Place::Keep);
        }
        // A move onto a point plays its cue before the announcement (A11Y-10, A11Y-20).
        let cue = matches!(step.outcome, Outcome::Moved(_))
            && self
                .cursor
                .nav
                .as_ref()
                .is_some_and(|cursor| self.play_cue(cursor.node()));
        let announced = step.announcement.is_some();
        if let Some(announcement) = step.announcement {
            self.transport.announce(announcement);
        }
        let cursor = self.send_cursor(Some(CursorOrigin::Nav), true);
        let (outcome, edge, reason, included) = match step.outcome {
            Outcome::Moved(_) => (NavOutcome::Moved, None, None, None),
            Outcome::Boundary { edge, .. } => {
                (NavOutcome::Boundary, Some(edge_name(edge)), None, None)
            }
            Outcome::Invalid { reason, .. } => {
                (NavOutcome::Invalid, None, Some(reason_name(reason)), None)
            }
            Outcome::Describe { .. } => (NavOutcome::Describe, None, None, None),
            Outcome::Toggled { included, .. } => (NavOutcome::Toggled, None, None, Some(included)),
            _ => (NavOutcome::Invalid, None, Some("notHere".to_owned()), None),
        };
        Reply::Nav(NavResult {
            cursor,
            outcome,
            edge,
            reason,
            included,
            earcon: step.outcome.earcon().map(|earcon| earcon.id().to_owned()),
            highlight: step.highlight,
            cue,
            announced,
        })
    }

    /// `nav_where`: announces where the cursor is (keyboard §6, A11Y-07). The cursor does
    /// not move and no `cursor` event is sent.
    ///
    /// # Errors
    ///
    /// `SNR-APP-090` when no compiled Score has a navigation tree.
    pub(super) fn nav_where(&self) -> Result<Reply, IpcError> {
        if self.live.is_some() {
            return Ok(Reply::Announce {
                queued: self.say_not_while_live(),
            });
        }
        let settings = self.composer_settings();
        let tree = self
            .compiled
            .as_ref()
            .and_then(sonarithm::Compiled::nav)
            .ok_or_else(no_tree)?;
        let report = if let Some(cursor) = &self.cursor.nav {
            cursor.where_am_i(tree)
        } else {
            let mut cursor = Cursor::new();
            cursor.set_excluded(self.cursor.excluded.iter().copied());
            cursor.where_am_i(tree)
        };
        let announcement = self.localizer.as_ref().and_then(|localizer| {
            Composer::with_memory(localizer, settings, self.cursor.memory.clone())
                .where_am_i(tree, &report)
                .ok()
        });
        let queued = announcement.is_some();
        if let Some(announcement) = announcement {
            self.transport.announce(announcement);
        }
        Ok(Reply::Announce { queued })
    }

    /// While a filter excludes a series, an export still renders the whole compiled Score;
    /// this says so when an export starts, until the export dialog (B05-T05) shows it.
    pub(super) fn announce_export_scope(&self) {
        if self.cursor.excluded.is_empty() {
            return;
        }
        let Some(text) = self.localizer.as_ref().and_then(|localizer| {
            localizer
                .format("announce-export-all-series", &sonarithm_i18n::Args::new())
                .ok()
        }) else {
            return;
        };
        self.transport
            .announce(sonarithm_audaxis::announce::Announcement::status(
                text.clone(),
                text,
            ));
    }

    /// Loads the playback Score into the transport, with the tracks it leaves out. The
    /// playhead then stands at `place`.
    pub(super) fn load_playback(&mut self, place: Place) {
        let excluded = self
            .excluded_tracks()
            .iter()
            .map(ToString::to_string)
            .collect();
        self.transport.load(
            self.playback_score(),
            place,
            excluded,
            self.instruments.clone(),
        );
        self.live_heard = false;
    }

    /// The compiled Score's tracks of the series the filters took out, in track order.
    pub(super) fn excluded_tracks(&self) -> BTreeSet<TrackId> {
        let Some(tree) = self.compiled.as_ref().and_then(sonarithm::Compiled::nav) else {
            return BTreeSet::new();
        };
        self.cursor
            .excluded
            .iter()
            .filter_map(|&id| match tree.node(id).map(|node| &node.kind) {
                Some(NavKind::Series(series)) => Some(series.track.clone()),
                _ => None,
            })
            .collect()
    }

    /// `nav_query`: answers a query about the cursor's series (keyboard §7), announced as a
    /// response. The cursor does not move and no `cursor` event is sent.
    ///
    /// # Errors
    ///
    /// `SNR-APP-090` when no compiled Score has a navigation tree.
    pub(super) fn nav_query(&self, query: &NavQuery) -> Result<Reply, IpcError> {
        if self.live.is_some() {
            return Ok(Reply::Announce {
                queued: self.say_not_while_live(),
            });
        }
        let settings = self.composer_settings();
        let tree = self
            .compiled
            .as_ref()
            .and_then(sonarithm::Compiled::nav)
            .ok_or_else(no_tree)?;
        let cursor = self.cursor.nav.clone().unwrap_or_else(|| {
            let mut cursor = Cursor::new();
            cursor.set_excluded(self.cursor.excluded.iter().copied());
            cursor
        });
        let statistic = |statistic| self.statistic(tree, &cursor, statistic);
        let query = match query {
            NavQuery::Summary => Query::Summary,
            NavQuery::Minimum => Query::Minimum,
            NavQuery::Maximum => Query::Maximum,
            NavQuery::Range => Query::Range,
            NavQuery::ValueAt { x } => Query::ValueAt(x_target(x)),
            NavQuery::Mean => statistic(Statistic::Mean),
            NavQuery::Median => statistic(Statistic::Median),
            NavQuery::Mode => statistic(Statistic::Mode),
            NavQuery::StandardDeviation => statistic(Statistic::StandardDeviation),
            NavQuery::Sum => statistic(Statistic::Sum),
            NavQuery::Count => statistic(Statistic::Count),
        };
        let announcement = self.localizer.as_ref().and_then(|localizer| {
            Composer::with_memory(localizer, settings, self.cursor.memory.clone())
                .query(tree, &cursor, &query)
                .ok()
        });
        let queued = announcement.is_some();
        if let Some(announcement) = announcement {
            self.transport.announce(announcement);
        }
        Ok(Reply::Announce { queued })
    }

    /// A statistic over the series the cursor is in (else the first series), computed by
    /// ECHOMETRIC (C05-T06): each point's row, value and whether it is an estimate (not
    /// `exact`, `vector` or `user_edited`, 03 §4), in row order.
    /// `statistic` over the explorer's series: every row it plays (the navigation tree holds
    /// each point of a series, after the track's own filter; nothing thins or windows it,
    /// and live streams are not in it). With no series of its own, or one a filter took
    /// out, the first series the filters keep.
    fn statistic(&self, tree: &NavTree, cursor: &Cursor, statistic: Statistic) -> Query {
        // The series the composer words the answer for (`Cursor::query_series`).
        let series = cursor.query_series(tree);
        let mut values: Vec<query::Value> = Vec::new();
        let mut table = None;
        if let Some(series) = series {
            for point in tree.points(series) {
                if let Some(NavKind::Point(p)) = tree.node(point).map(|n| &n.kind) {
                    table.get_or_insert((p.row.table, p.row.generation));
                    values.push(query::Value {
                        row: p.row.row,
                        value: p.value,
                        estimated: !p.provenance.class.states_plainly(),
                    });
                }
            }
        }
        values.sort_by_key(|v| v.row);
        let node = series.and_then(|s| match tree.node(s).map(|n| &n.kind) {
            Some(NavKind::Series(node)) => Some(node),
            _ => None,
        });
        let field = node.and_then(|n| n.field.clone());
        let (table, generation) =
            table.unwrap_or((sonarithm_core::TableId(0), sonarithm_core::Generation(0)));
        let interval = node.is_some_and(|n| interval_unit(n.unit.as_deref(), n.ucum.as_deref()));
        let scope = query::Scope {
            table,
            generation,
            scale: self.scale(table, field.as_deref()),
            measure: self.measure(table, field.as_deref(), interval),
            values: &values,
        };
        Query::Statistic(query::answer(&scope, statistic))
    }

    /// Whether a mode means anything for `field` of `table`: a nominal or ordinal field is
    /// discrete. Quantitative and temporal fields are continuous, and so is a field with no
    /// semantic type, so a mode is never stated for an untyped column of floats (keyboard §7).
    fn scale(&self, table: sonarithm_core::TableId, field: Option<&str>) -> query::Scale {
        use sonarithm_data::FieldType;
        let ftype = field.and_then(|field| {
            self.datasets
                .values()
                .flat_map(|open| open.bundle.tables())
                .find(|t| t.id() == table)
                .and_then(|t| t.field_meta(field).ok())
                .and_then(|meta| meta.ftype)
        });
        match ftype {
            Some(FieldType::Nominal | FieldType::Ordinal) => query::Scale::Discrete,
            _ => query::Scale::Continuous,
        }
    }

    /// What `field`'s numbers measure (C05-T06 review): a temporal field's are dates (days
    /// since 1970, for a date column) or instants (seconds, for other date and time
    /// columns), as AUDAXIS reads them; a temporal field of plain numbers (years) and a
    /// temperature on an interval scale do not add up; anything else is an amount.
    fn measure(
        &self,
        table: sonarithm_core::TableId,
        field: Option<&str>,
        interval: bool,
    ) -> query::Measure {
        use arrow_array::types::{ArrowPrimitiveType, Date32Type};
        use sonarithm_data::FieldType;
        let found = field.and_then(|field| {
            let t = self
                .datasets
                .values()
                .flat_map(|open| open.bundle.tables())
                .find(|t| t.id() == table)?;
            let ftype = t.field_meta(field).ok().and_then(|meta| meta.ftype);
            let column = t.column(field).ok()?;
            Some((ftype, column.data_type().clone()))
        });
        match found {
            Some((_, dtype)) if dtype == Date32Type::DATA_TYPE => query::Measure::Days,
            Some((_, dtype)) if dtype.is_temporal() => query::Measure::Seconds,
            Some((Some(FieldType::Temporal), _)) => query::Measure::Interval,
            _ if interval => query::Measure::Interval,
            _ => query::Measure::Amount,
        }
    }

    /// The Score the transport plays: the compiled Score without the excluded series' tracks,
    /// markers and insight cues ([`sonarithm::Compiled::playback_score`]); the header and
    /// every other track are the compiled Score's own, so it is still the compiler's Score
    /// IR (ADR-0005).
    pub(super) fn playback_score(&self) -> Option<Arc<Score>> {
        let compiled = self.compiled.as_ref()?;
        Some(Arc::new(compiled.playback_score(&self.excluded_tracks())))
    }

    /// The track of the explorer's series, read before a compile replaces the tree.
    pub(super) fn nav_series_track(&self) -> Option<TrackId> {
        let tree = self.compiled.as_ref().and_then(sonarithm::Compiled::nav)?;
        let series = self.cursor.nav.as_ref().and_then(Cursor::series)?;
        match tree.node(series).map(|node| &node.kind) {
            Some(NavKind::Series(node)) => Some(node.track.clone()),
            _ => None,
        }
    }

    /// After a compile: node IDs may have changed, so the excluded series and the
    /// explorer's series are found again by their tracks (labels need not be unique: two
    /// tracks can read one field), the explorer's node from the row, and the composer
    /// forgets which series it named last.
    pub(super) fn renumber_nav(&mut self, excluded: &BTreeSet<TrackId>, series: Option<&TrackId>) {
        self.cursor.memory.clear();
        self.cursor.nav = None;
        let Some(tree) = self.compiled.as_ref().and_then(sonarithm::Compiled::nav) else {
            self.cursor.excluded.clear();
            return;
        };
        let track_of = |id: NavNodeId| match tree.node(id).map(|node| &node.kind) {
            Some(NavKind::Series(node)) => Some(&node.track),
            _ => None,
        };
        self.cursor.excluded = tree
            .series()
            .filter(|&id| track_of(id).is_some_and(|track| excluded.contains(track)))
            .collect();
        let prefer = series.and_then(|wanted| {
            tree.series()
                .find(|&id| track_of(id).is_some_and(|track| track == wanted))
        });
        self.place_nav_in(prefer);
    }

    /// Puts the explorer's node on the cursor row's point, keeping the excluded series;
    /// no node when the row is not a point. The point is in the explorer's own series when
    /// the row has one there (keyboard §4.2: the series stays until a lateral move).
    pub(super) fn place_nav(&mut self) {
        let prefer = self.cursor.nav.as_ref().and_then(Cursor::series);
        self.place_nav_in(prefer);
    }

    fn place_nav_in(&mut self, prefer: Option<NavNodeId>) {
        let point = self.row_point_in(prefer);
        let nav = match (
            self.compiled.as_ref().and_then(sonarithm::Compiled::nav),
            point,
        ) {
            (Some(tree), Some(point)) => {
                let mut cursor = self.cursor.nav.take().unwrap_or_default();
                cursor.set_excluded(self.cursor.excluded.iter().copied());
                cursor.place(tree, point).then_some(cursor)
            }
            _ => None,
        };
        self.cursor.nav = nav;
    }
}

/// The row a cursor's node stands for: a point's own row; for a series or a segment, the
/// series' point nearest the cursor's x. Other nodes (axes, insights, filters) leave the
/// row where it was.
fn row_after(tree: &NavTree, cursor: &Cursor) -> Option<(sonarithm_core::TableId, u64)> {
    let node = tree.node(cursor.node())?;
    let point = match &node.kind {
        NavKind::Point(_) => cursor.node(),
        NavKind::Series(_) | NavKind::Segment(_) => {
            let x = cursor.x()?;
            let series = cursor.series()?;
            tree.points(series).into_iter().min_by(|&a, &b| {
                let distance = |id: NavNodeId| {
                    tree.node(id)
                        .and_then(|n| n.span)
                        .map_or(f64::INFINITY, |span| (span.start - x).abs())
                };
                distance(a).total_cmp(&distance(b))
            })?
        }
        _ => return None,
    };
    match &tree.node(point)?.kind {
        NavKind::Point(p) => Some((p.row.table, p.row.row)),
        _ => None,
    }
}

fn to_verb(verb: &NavVerb) -> Verb {
    match verb {
        NavVerb::Next => Verb::Next,
        NavVerb::Previous => Verb::Previous,
        NavVerb::JumpForward => Verb::JumpForward,
        NavVerb::JumpBack => Verb::JumpBack,
        NavVerb::First => Verb::First,
        NavVerb::Last => Verb::Last,
        NavVerb::Into => Verb::Into,
        NavVerb::Out => Verb::Out,
        NavVerb::Activate => Verb::Activate,
        NavVerb::NextSeries => Verb::NextSeries,
        NavVerb::PreviousSeries => Verb::PreviousSeries,
        NavVerb::Maximum => Verb::Maximum,
        NavVerb::Minimum => Verb::Minimum,
        NavVerb::NextInsight => Verb::NextInsight,
        NavVerb::PreviousInsight => Verb::PreviousInsight,
        NavVerb::Landmark { landmark } => Verb::Landmark(match landmark {
            NavLandmark::XAxis => Landmark::XAxis,
            NavLandmark::YAxis => Landmark::YAxis,
            NavLandmark::Insights => Landmark::Insights,
            NavLandmark::Filters => Landmark::Filters,
            NavLandmark::Dataset => Landmark::Dataset,
        }),
        NavVerb::GoTo { x } => Verb::GoTo(x_target(x)),
        NavVerb::FindValue { value } => Verb::FindValue(*value),
    }
}

fn x_target(x: &NavX) -> XTarget {
    match x {
        NavX::Number(value) => XTarget::Number(*value),
        NavX::Category(name) => XTarget::Category(name.clone()),
    }
}

fn edge_name(edge: Edge) -> String {
    match edge {
        Edge::First => "first",
        Edge::Last => "last",
        Edge::Top => "top",
        Edge::Bottom => "bottom",
    }
    .to_owned()
}

fn reason_name(reason: Invalid) -> String {
    match reason {
        Invalid::OneSeries => "oneSeries",
        Invalid::NotInSeries => "notInSeries",
        Invalid::NoValues => "noValues",
        Invalid::NoInsights => "noInsights",
        Invalid::NotFound => "notFound",
        Invalid::NoLandmark => "noLandmark",
        _ => "notHere",
    }
    .to_owned()
}

fn no_tree() -> IpcError {
    IpcError::new(
        &codes::NAV_NO_TREE,
        "There is nothing to explore yet. Compile the spec first.",
    )
}

/// Whether a unit is a temperature on an interval scale (°C, °F), whose zero is arbitrary,
/// so a sum of its values means nothing. Kelvin is a ratio scale and adds up.
fn interval_unit(unit: Option<&str>, ucum: Option<&str>) -> bool {
    matches!(ucum, Some("Cel" | "[degF]"))
        || unit.is_some_and(|u| matches!(u.trim(), "°C" | "℃" | "degC" | "°F" | "℉" | "degF"))
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use serde_json::{Value, json};
    use sonarithm_core::{Score, ScoreEvent, TrackId, TrackRole};

    use crate::ipc::Event;
    use crate::testing::TempDir;
    use crate::{App, AppConfig, AudioOutput, CollectingSink};

    /// C05-T06 review: Celsius and Fahrenheit are interval scales, whose sums mean nothing;
    /// Kelvin and other units add up.
    #[test]
    fn temperatures_in_celsius_and_fahrenheit_are_interval_scales() {
        assert!(super::interval_unit(Some("°C"), None));
        assert!(super::interval_unit(None, Some("[degF]")));
        assert!(super::interval_unit(Some("whatever"), Some("Cel")));
        assert!(!super::interval_unit(Some("K"), Some("K")));
        assert!(!super::interval_unit(Some("mm"), None));
        assert!(!super::interval_unit(None, None));
    }

    /// Keyboard section 3 (Filters): a filtered series leaves playback, while the compiled
    /// Score, which exports render, keeps every track.
    #[test]
    fn b03_t09_playback_leaves_out_an_excluded_series_and_the_export_score_does_not() {
        let dir = TempDir::new("nav-playback");
        let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
        let mut app = App::new(config, Arc::new(CollectingSink::new())).unwrap();
        let csv = dir.path().join("w.csv");
        std::fs::write(&csv, "day,temp,rain\n1,8.5,3\n2,9.25,0\n").unwrap();
        let spec = json!({
            "specVersion": "0.1",
            "data": { "source": { "kind": "dataset", "id": "d1" } },
            "substrate": { "time": { "field": "day" } },
            "tracks": [
                { "id": "temp", "mark": "tone", "channels": { "pitch": { "field": "temp" } } },
                { "id": "rain", "mark": "tone", "channels": { "pitch": { "field": "rain" } } }
            ]
        })
        .to_string();
        for request in [
            json!({ "command": "dataset_open", "args": { "path": csv } }),
            json!({ "command": "spec_set", "args": { "text": spec } }),
            json!({ "command": "compile" }),
            json!({ "command": "nav_move", "args": { "verb": { "verb": "landmark", "landmark": "filters" } } }),
            json!({ "command": "nav_move", "args": { "verb": { "verb": "into" } } }),
        ] {
            app.dispatch_json(&request.to_string()).unwrap();
        }
        // C05-T05, PB-10: the app's compiles keep no data for descriptions.
        assert!(!app.compiled.as_ref().unwrap().keeps_data());
        let canonical = app.compiled.as_ref().unwrap().score().clone();
        assert_eq!(
            app.playback_score().unwrap().canonical_json().unwrap(),
            canonical.canonical_json().unwrap(),
            "nothing excluded: playback is the compiled Score, byte for byte"
        );
        let toggled = app
            .dispatch_json(
                &json!({ "command": "nav_move", "args": { "verb": { "verb": "activate" } } })
                    .to_string(),
            )
            .unwrap();
        assert_eq!(toggled["included"], false);
        let playing = app.playback_score().unwrap();
        // Only one track is gone: the excluded series' own.
        let gone: Vec<&str> = canonical
            .tracks
            .iter()
            .filter(|track| !playing.tracks.iter().any(|p| p.id == track.id))
            .map(|track| track.id.as_str())
            .collect();
        assert_eq!(gone.len(), 1, "{gone:?}");
        assert_eq!(playing.tracks.len(), canonical.tracks.len() - 1);
        // Everything else is the compiled Score's own, bit for bit and in order.
        let kept = canonical
            .tracks
            .iter()
            .filter(|track| track.id.as_str() != gone[0]);
        for (playing, compiled) in playing.tracks.iter().zip(kept) {
            assert_eq!(bytes(playing), bytes(compiled), "track {}", compiled.id);
        }
        assert_eq!(bytes(&playing.header), bytes(&canonical.header));
        assert_eq!(
            playing.markers, canonical.markers,
            "no insights in this spec"
        );
        // The compiled Score, which exports render, keeps every track.
        assert_eq!(
            app.compiled
                .as_ref()
                .unwrap()
                .score()
                .canonical_json()
                .unwrap(),
            canonical.canonical_json().unwrap()
        );
        // The transport says what it leaves out, so what plays is not taken for the Score.
        let transport = app
            .dispatch_json(&json!({ "command": "transport_state" }).to_string())
            .unwrap();
        assert_eq!(transport["excludedTracks"], json!([gone[0]]));
    }

    /// 40 rows of the levels `temp`, with an outlier at row 10, and `rain`, at row 20.
    fn rows() -> impl Iterator<Item = (u32, u32, u32)> {
        let level = |day: u32, spike: u32| if day == spike { 1_000 } else { day % 3 };
        (0..40).map(move |day| (day, level(day, 10), level(day, 20)))
    }

    /// A spec of both series and their outliers, from `source`.
    fn outliers_spec(source: &Value) -> Value {
        json!({ "command": "spec_set", "args": { "text": json!({
            "specVersion": "0.1",
            "data": { "source": source },
            "substrate": { "time": { "field": "day", "pace": { "pointsPerSecond": 20 } } },
            "tracks": [
                { "id": "temp", "mark": "tone", "channels": { "pitch": { "field": "temp" } } },
                { "id": "rain", "mark": "tone", "channels": { "pitch": { "field": "rain" } } }
            ],
            "analysis": { "detect": ["outliers"] }
        }).to_string() } })
    }

    fn send(app: &mut App, request: &Value) -> Value {
        app.dispatch_json(&request.to_string()).unwrap()
    }

    /// Enter on the explorer's filter: whether its series is now included.
    fn toggle(app: &mut App) -> bool {
        let request = json!({ "command": "nav_move", "args": { "verb": { "verb": "activate" } } });
        send(app, &request)["included"].as_bool().unwrap()
    }

    /// An app with both series compiled and the explorer on the first filter, of `temp`.
    fn on_the_first_filter(dir: &TempDir) -> (App, CollectingSink) {
        let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
        let sink = CollectingSink::new();
        let mut app = App::new(config, Arc::new(sink.clone())).unwrap();
        let lines: Vec<String> = rows()
            .map(|(day, temp, rain)| format!("{day},{temp},{rain}"))
            .collect();
        let csv = dir.path().join("w.csv");
        std::fs::write(&csv, format!("day,temp,rain\n{}\n", lines.join("\n"))).unwrap();
        for request in [
            json!({ "command": "dataset_open", "args": { "path": csv } }),
            outliers_spec(&json!({ "kind": "dataset", "id": "d1" })),
            json!({ "command": "compile" }),
            json!({ "command": "nav_move", "args": { "verb": { "verb": "landmark", "landmark": "filters" } } }),
            json!({ "command": "nav_move", "args": { "verb": { "verb": "into" } } }),
        ] {
            send(&mut app, &request);
        }
        (app, sink)
    }

    /// The rows of the insight cues of `score`, and the tracks its markers name.
    fn insights(score: &Score) -> (Vec<u64>, Vec<&str>) {
        let rows = score
            .tracks
            .iter()
            .filter(|track| track.id.as_str() == "echometric.insights")
            .flat_map(|track| &track.events)
            .filter_map(|event| match event {
                ScoreEvent::Earcon(earcon) => earcon.src.map(|src| src.row),
                _ => None,
            })
            .collect();
        let tracks = score
            .markers
            .iter()
            .filter_map(|marker| marker.track.as_ref().map(TrackId::as_str))
            .collect();
        (rows, tracks)
    }

    /// A11Y-24, RFC-0009 §3 (C05-T14): a filter takes the series' insight cues and markers
    /// out of playback, and the same filter again gives back the compiled Score, byte for
    /// byte.
    #[test]
    fn a11y_24_toggling_a_filter_twice_gives_back_the_compiled_score() {
        let dir = TempDir::new("nav-insight-cues");
        let (mut app, _) = on_the_first_filter(&dir);
        let canonical = app.compiled.as_ref().unwrap().score().clone();
        assert_eq!(insights(&canonical), (vec![10, 20], vec!["temp", "rain"]));

        assert!(!toggle(&mut app));
        let playing = app.transport.loaded().unwrap();
        assert_eq!(insights(&playing), (vec![20], vec!["rain"]));

        assert!(toggle(&mut app));
        assert_eq!(
            bytes(app.transport.loaded().unwrap().as_ref()),
            bytes(&canonical)
        );
    }

    /// Keyboard §9.1 and §11, 08 §4, SDR-35: the configured alarms of a live stream are
    /// spoken while it plays, with speech off. Each is said once although the windows overlap,
    /// and names its series and its value with the unit. While a series' alarm stays on, the next one is logged and not spoken.
    #[test]
    fn sdr_35_live_alarms_are_spoken_once_with_speech_off() {
        live_alarms("nav-live-alarms", "tone", None);
    }

    /// The same with a window of 25 rows (1.25 s) that slides: an alarm's row has another
    /// number in each window, and has left the window when the playhead comes to it. It is
    /// still said, and once: a true alarm is never dropped (08 §4).
    #[test]
    fn sdr_35_an_alarm_is_said_after_its_row_has_left_the_window() {
        live_alarms("nav-live-alarms-sliding", "tone", Some(25));
    }

    /// F-265: the same alarms on series that play as glides, which no note plays.
    #[test]
    fn sdr_35_alarms_on_glides_are_spoken_too() {
        live_alarms("nav-live-alarms-glide", "glide", None);
    }

    /// The alarms announced so far, spoken or only logged.
    fn alarms_of(sink: &CollectingSink) -> Vec<crate::ipc::AnnouncementInfo> {
        sink.events()
            .into_iter()
            .filter_map(|event| match event {
                Event::Announcement(info) if info.speech.starts_with("Alarm") => Some(info),
                _ => None,
            })
            .collect()
    }

    /// F-320: a live wave of 50 ± 20 with a period of 10 s, a little noise and a value of 400
    /// twice has exactly two alarms, both about a 400. Both are spoken: the second comes more
    /// than 10 s after the first, when that condition is over (keyboard §9.1). An alarm is spoken
    /// with speech off too, and then nothing else delays the start.
    #[test]
    fn f_320_a_live_wave_with_two_spikes_has_two_alarms() {
        let dir = TempDir::new("nav-live-wave");
        let (mut app, sink) = on_the_first_filter(&dir);
        let file = dir.path().join("wave.ndjson");
        std::fs::write(&file, "").unwrap();
        let stream = json!({ "kind": "stream", "transport": "tail", "path": file,
            "window": { "s": 30 } });
        let spec = json!({
            "specVersion": "0.1",
            "mode": "monitoring",
            "data": { "source": stream },
            "substrate": { "time": { "field": "t", "pace": { "secondsPerUnit": 1 } } },
            "tracks": [{ "id": "load", "mark": "glide", "channels": { "pitch": {
                "field": "load", "scale": { "domain": [0, 100] } } } }],
            "analysis": { "detect": ["outliers"] },
            "playback": { "monitor": { "alarms": [
                { "detector": "outliers", "salience": "high" }] } }
        });
        let offer =
            json!({ "command": "stream_offer", "args": { "transport": "tail", "path": file } });
        let token = send(&mut app, &offer)["token"].clone();
        for request in [
            json!({ "command": "modality_toggle", "args": { "modality": "speech" } }),
            json!({ "command": "stream_connect", "args": { "token": token } }),
            json!({ "command": "spec_set", "args": { "text": spec.to_string() } }),
            json!({ "command": "live_start", "args": { "stream": "s1" } }),
        ] {
            send(&mut app, &request);
        }
        let list = json!({ "command": "stream_list" });
        let begin = Instant::now();
        while send(&mut app, &list)["streams"][0]["connection"] != "connected" {
            assert!(begin.elapsed() < Duration::from_secs(10), "no connection");
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut out = std::fs::OpenOptions::new()
            .append(true)
            .open(&file)
            .unwrap();
        let value = |row: u32| {
            let wave =
                20.0 * sonarithm_core::math::sin(std::f64::consts::TAU * f64::from(row) / 50.0);
            let noise = f64::from(row * 37 % 101) / 101.0 - 0.5;
            ((50.0 + wave + noise) * 100.0).round() / 100.0
        };
        let said = || -> Vec<(String, bool)> {
            alarms_of(&sink)
                .into_iter()
                .map(|info| (info.speech, info.muted))
                .collect()
        };
        // Five rows are a second. After 25 s of them the rows come 3 s before the playhead, so
        // that a slow machine only takes longer. The first spike comes when it plays, the
        // second when the first has been said for more than 10 s. Both are in the window then.
        // Three seconds of data follow the last alarm.
        let start = Instant::now();
        let (mut written, mut spikes, mut playing) = (0_u32, 0, false);
        let mut until = 25.0;
        let mut heard: Vec<Instant> = Vec::new();
        let mut end = u32::MAX;
        while written < end {
            // About 36 s when nothing is late. A macOS machine of CI's needed more than 40 s,
            // with both alarms said.
            assert!(start.elapsed() < Duration::from_secs(120), "{:?}", said());
            while f64::from(written) / 5.0 < until {
                let row = written;
                written += 1;
                let ready = match spikes {
                    0 => playing,
                    1 => heard
                        .first()
                        .is_some_and(|at| at.elapsed() > Duration::from_millis(10_100)),
                    _ => false,
                };
                spikes += u32::from(ready);
                let load = if ready { 400.0 } else { value(row) };
                writeln!(
                    out,
                    "{}",
                    json!({ "t": f64::from(row) / 5.0, "load": load })
                )
                .unwrap();
            }
            std::thread::sleep(Duration::from_millis(20));
            let state = send(&mut app, &json!({ "command": "transport_state" }));
            until = state["positionS"].as_f64().unwrap() + 3.0;
            if state["status"] != "playing" && state["positionS"].as_f64().unwrap() > 0.5 {
                send(&mut app, &json!({ "command": "transport_play" }));
            }
            // The sound waits until the app has said that it starts.
            playing = state["status"] == "playing" && state["liveWaiting"] == false;
            if said().len() > heard.len() {
                heard.push(Instant::now());
                if heard.len() == 2 {
                    end = written + 15;
                }
            }
        }
        send(&mut app, &json!({ "command": "live_stop" }));
        let alarm = || ("Alarm: outlier. load. 400".to_owned(), false);
        assert_eq!(said(), [alarm(), alarm()]);
    }

    /// Plays a live stream with alarms as `mark`, with the newest `window` rows or all of
    /// them, and checks what is said.
    fn live_alarms(label: &str, mark: &str, window: Option<u32>) {
        let dir = TempDir::new(label);
        let (mut app, sink) = on_the_first_filter(&dir);
        let file = dir.path().join("live.ndjson");
        std::fs::write(&file, "").unwrap();
        let offer =
            json!({ "command": "stream_offer", "args": { "transport": "tail", "path": file } });
        let token = send(&mut app, &offer)["token"].clone();
        let mut spec =
            outliers_spec(&json!({ "kind": "stream", "transport": "tail", "path": file }));
        let text = spec["args"]["text"].as_str().unwrap();
        let mut monitoring: Value = serde_json::from_str(text).unwrap();
        monitoring["mode"] = json!("monitoring");
        for track in monitoring["tracks"].as_array_mut().unwrap() {
            track["mark"] = json!(mark);
        }
        if let Some(rows) = window {
            // The time field counts rows.
            monitoring["data"]["source"]["window"] = json!({ "s": rows });
        }
        monitoring["data"]["fields"] =
            json!({ "temp": { "unit": "°C" }, "rain": { "unit": "mm" } });
        monitoring["playback"] =
            json!({ "monitor": { "alarms": [{ "detector": "outliers", "salience": "high" }] } });
        spec["args"]["text"] = json!(monitoring.to_string());
        for request in [
            json!({ "command": "modality_toggle", "args": { "modality": "speech" } }),
            json!({ "command": "stream_connect", "args": { "token": token } }),
            spec,
            json!({ "command": "live_start", "args": { "stream": "s1" } }),
        ] {
            send(&mut app, &request);
        }
        // A followed file is read from its end, so rows count once it is open.
        let list = json!({ "command": "stream_list" });
        let begin = Instant::now();
        while send(&mut app, &list)["streams"][0]["connection"] != "connected" {
            assert!(begin.elapsed() < Duration::from_secs(10), "no connection");
            std::thread::sleep(Duration::from_millis(10));
        }
        // The rows wait for the app, not for a clock, so that the test is the same on a slow
        // machine: a window is compiled about once a second, and the next 20 rows are written
        // when the newest one has the rows before them. So every row is in a window, with rows
        // on both sides. `temp` has outliers at rows 5, 30 and 36, `rain` at row 30 too: two
        // conditions start at the same moment.
        let mut out = std::fs::OpenOptions::new()
            .append(true)
            .open(&file)
            .unwrap();
        let alarms = || alarms_of(&sink);
        let start = Instant::now();
        let mut written = 0_u32;
        // Writes the rows before `end` and waits until the newest window has them. A row is
        // 0.05 s of the timeline.
        let mut rows_to = |app: &mut App, end: u32| -> Value {
            for day in written..end {
                let spike = |at: &[u32]| if at.contains(&day) { 1_000 } else { day % 3 };
                let (temp, rain) = (spike(&[5, 30, 36]), spike(&[30]));
                writeln!(out, "{}", json!({ "day": day, "temp": temp, "rain": rain })).unwrap();
            }
            written = end;
            loop {
                assert!(start.elapsed() < Duration::from_secs(25), "{:?}", alarms());
                let state = send(app, &json!({ "command": "transport_state" }));
                if state["durationS"].as_f64().unwrap() > f64::from(end - 1) * 0.05 - 1e-6 {
                    return state;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        };
        // The timeline begins with the first window, so that one must have the first row.
        for end in [20, 40, 60] {
            rows_to(&mut app, end);
        }
        // Until it plays, the playhead is 2 s behind the newest window: before row 30, and
        // after row 5. The window has only rows after 36 by now, if it is one of 25.
        let state = rows_to(&mut app, 65);
        let place = |name: &str| state[name].as_f64().unwrap() / 0.05;
        assert!((6.0..30.0).contains(&place("positionS")), "{state}");
        if let Some(rows) = window {
            assert!(place("durationS") - f64::from(rows) > 37.0, "{state}");
        }
        assert!(alarms().is_empty(), "{:?}", alarms());
        let playing = send(&mut app, &json!({ "command": "transport_play" }));
        assert_eq!(playing["status"], "playing", "{playing}");
        // Rows go on while the alarms are said, and for two windows more, in which nothing may
        // be said again.
        let mut end = 65;
        let mut more = 0;
        while more < 2 {
            more += u32::from(alarms().len() >= 3);
            end += 20;
            rows_to(&mut app, end);
        }
        send(&mut app, &json!({ "command": "live_stop" }));
        let alarms = alarms();
        let said: Vec<(&str, bool)> = alarms
            .iter()
            .map(|info| (info.speech.as_str(), info.muted))
            .collect();
        assert_eq!(
            said,
            [
                ("Alarm: outlier. temp. 1,000 degrees C", false),
                ("Alarm: outlier. rain. 1,000 millimeters", false),
                // The alarm of `temp` is still on: logged, not spoken.
                ("Alarm: outlier. temp. 1,000 degrees C", true),
            ]
        );
        assert!(alarms.iter().all(|info| info.assertive), "{alarms:?}");
    }

    /// 04 §6.3's example and C03-T07's decision (one glide of `FUNCTION_DURATION_S` along x,
    /// with the critical points as earcons): "Choose what to hear" on a function plays the
    /// same sounds at the same times as `Function::spec`, which the command line and Python
    /// use. Before, it played each of 1,000 samples as a tone, for over five minutes.
    #[test]
    fn a_functions_quick_spec_plays_as_the_facades_function_spec() {
        let sounds = |score: &Score| -> Vec<(String, Vec<Value>)> {
            score
                .tracks
                .iter()
                // The legend says the title, which the app takes from the dataset.
                .filter(|track| track.role != TrackRole::Speech)
                .map(|track| {
                    let events = track.events.iter().map(|event| match event {
                        ScoreEvent::Glide(glide) => json!(
                            glide
                                .curve
                                .iter()
                                .map(|p| (p.t.0, p.pitch.0))
                                .collect::<Vec<_>>()
                        ),
                        ScoreEvent::Earcon(earcon) => json!([earcon.t.0, earcon.kind]),
                        other => json!(other),
                    });
                    (format!("{:?}", track.role), events.collect())
                })
                .collect()
        };
        for (expr, domain) in [("x^3 - 3*x", [-3.0, 3.0]), ("1/x", [-2.0, 5.0])] {
            let dir = TempDir::new("nav-function");
            let config = AppConfig::new(dir.path().join("config")).with_audio(AudioOutput::null());
            let mut app = App::new(config, Arc::new(CollectingSink::new())).unwrap();
            for request in [
                json!({ "command": "function_open", "args": { "expr": expr, "domain": domain } }),
                json!({ "command": "spec_quick", "args": { "dataset": "d1", "x": "x", "y": "y" } }),
                json!({ "command": "compile" }),
            ] {
                send(&mut app, &request);
            }
            let played = app.compiled.as_ref().unwrap().score();
            let source = sonarithm::FunctionSpec::new(expr, domain);
            let spec = sonarithm::read_function(&source).unwrap().spec();
            // With the app's engines: the command line and Python have no reference tone.
            let facade = sonarithm::Sonarithm::builder()
                .with_default_engines()
                .with_navigation()
                .build()
                .unwrap()
                .compile(&spec)
                .unwrap();
            let differ = sounds(played)
                .into_iter()
                .zip(sounds(facade.score()))
                .position(|(played, facade)| played != facade);
            assert_eq!(differ, None, "{expr}: the track that differs");
            assert_eq!(played.tracks.len(), facade.score().tracks.len());
            let duration = played.header.duration.0;
            assert!(
                (duration - sonarithm::FUNCTION_DURATION_S).abs() < 0.5,
                "{expr}: {duration} s"
            );
        }
    }

    /// Serialized bytes, for a bit-for-bit comparison (`serde_json` writes every `f64` so that
    /// it reads back exactly).
    fn bytes<T: serde::Serialize>(value: &T) -> Vec<u8> {
        serde_json::to_vec(value).unwrap()
    }
}
