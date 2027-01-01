// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Filled areas (#519), read from the profiles of connected components.
//!
//! **Clean room (ADR-0022).** WPD's user documentation (register CR-01) has no extraction for
//! areas. What an area is here, how it is told from bars and from a band of a stacked chart,
//! and how its edge is read is SONARITHM's design, described on each function.

use std::collections::BTreeMap;

use super::components::{Component, Labels};
use super::lines::PixelPoint;

/// How far an edge may lie from its middle height and still be level, in pixels: a bar's end
/// is flat, up to anti-aliasing and compression.
const LEVEL: f64 = 3.0;

/// The share of an edge's columns that must be level for the edge to be a bar's.
const LEVEL_SHARE: f64 = 0.75;

/// The share of a shape's columns that must stand on the baseline, or lie on another series.
const STANDING: f64 = 0.8;

/// The share of its width in which a curve or a band has columns: more gaps, and it is bars.
const UNBROKEN: f64 = 0.9;

/// The narrowest area, as a share of the plot's width: anything narrower is a mark.
pub(crate) const MIN_WIDTH: f64 = 0.1;

/// One column's extent within a component: its top and bottom pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Column {
    pub(crate) x: u32,
    pub(crate) top: u32,
    pub(crate) bottom: u32,
}

/// Component `index` column by column, if it is solid: at least 90 % of the spans between
/// each column's top and bottom pixel are filled. Hollow marks and curves with holes are not.
pub(crate) fn profile(labels: &Labels, index: usize, c: &Component) -> Option<Vec<Column>> {
    let mut columns = Vec::new();
    let mut spans = 0_u64;
    for x in c.min[0]..=c.max[0] {
        let mut rows = (c.min[1]..=c.max[1]).filter(|&y| labels.at(x, y) == Some(index));
        if let Some(top) = rows.next() {
            let bottom = rows.next_back().unwrap_or(top);
            spans += u64::from(bottom - top + 1);
            columns.push(Column { x, top, bottom });
        }
    }
    #[expect(clippy::cast_precision_loss, reason = "pixel counts")]
    let solid = f64::from(c.pixels) / spans.max(1) as f64;
    (solid >= 0.9).then_some(columns)
}

/// Whether an edge is level: at least three quarters of its rows lie within 3 pixels of their
/// median. A bar's end is, also one with rounded corners; an area's edge drifts.
pub(crate) fn is_level(rows: impl Iterator<Item = u32>) -> bool {
    let mut rows: Vec<u32> = rows.collect();
    rows.sort_unstable();
    let Some(&middle) = rows.get(rows.len() / 2) else {
        return true;
    };
    let near = rows
        .iter()
        .filter(|&&row| f64::from(row.abs_diff(middle)) <= LEVEL)
        .count();
    share(near, rows.len()) >= LEVEL_SHARE
}

#[expect(clippy::cast_precision_loss, reason = "column counts")]
fn share(part: usize, of: usize) -> f64 {
    part as f64 / of.max(1) as f64
}

/// Everything one colour draws, column by column, without specks under 4 pixels.
struct Colour {
    columns: Vec<Column>,
    pixels: u64,
    closeness: f64,
}

fn colour_columns(labels: &Labels) -> Colour {
    let mut by_column: BTreeMap<u32, Column> = BTreeMap::new();
    let (mut pixels, mut weight) = (0_u64, 0.0_f64);
    for (index, c) in labels.components.iter().enumerate() {
        if c.pixels < 4 {
            continue;
        }
        pixels += u64::from(c.pixels);
        weight += c.closeness() * f64::from(c.pixels);
        for x in c.min[0]..=c.max[0] {
            for y in c.min[1]..=c.max[1] {
                if labels.at(x, y) != Some(index) {
                    continue;
                }
                let new = Column {
                    x,
                    top: y,
                    bottom: y,
                };
                let column = by_column.entry(x).or_insert(new);
                column.top = column.top.min(y);
                column.bottom = column.bottom.max(y);
            }
        }
    }
    #[expect(clippy::cast_precision_loss, reason = "pixel counts")]
    let closeness = weight / pixels.max(1) as f64;
    Colour {
        columns: by_column.into_values().collect(),
        pixels,
        closeness,
    }
}

/// Whether what a colour draws on the row of value 0 is a curve and not bars (F-357). A curve
/// near zero is level and stands on the baseline as low bars do. It runs across at least
/// `min_width` pixels without gaps (in 90 % of its columns), which low bars do only where they
/// touch. And the two part where something rises: bars go up from the baseline, a curve leaves
/// it. So of the columns that are higher than `thinnest`, or that do not stand on the baseline
/// (within 3 pixels), fewer than half stand on it in a curve. Touching bars that are all as low
/// as a curve cannot be told from one and are read as one.
pub(crate) fn curve_at_zero(labels: &Labels, baseline: f64, min_width: f64, thinnest: f64) -> bool {
    let columns = colour_columns(labels).columns;
    #[expect(clippy::cast_precision_loss, reason = "column counts")]
    let wide = columns.len() as f64 >= min_width;
    if !wide || share(columns.len(), width(&columns)) < UNBROKEN {
        return false;
    }
    let (mut rising, mut standing) = (0_usize, 0_usize);
    for c in &columns {
        let (top, bottom) = (f64::from(c.top), f64::from(c.bottom) + 1.0);
        let stands = (top - baseline).abs().min((bottom - baseline).abs()) <= LEVEL;
        if !stands || bottom - top > thinnest {
            rising += 1;
            standing += usize::from(stands);
        }
    }
    rising == 0 || share(standing, rising) < 0.5
}

/// The columns from the first to the last, with any that are missing.
fn width(columns: &[Column]) -> usize {
    match (columns.first(), columns.last()) {
        (Some(first), Some(last)) => (last.x - first.x + 1) as usize,
        _ => 0,
    }
}

/// What a colour's solid, wide shape is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Shape {
    /// An area on the zero line: its edge, one point per column.
    Area(Vec<PixelPoint>),
    /// A shape that does not stand on the zero line over much of its width: a curve, an area
    /// between two curves, or a band of a stacked chart ([`lies_on`]).
    Floating(Vec<Column>),
}

/// The filled area one colour draws, if that is what it draws. All its pixels are profiled
/// together, column by column, since grid lines that shine through a pale fill cut it into
/// pieces. The columns must be solid (90 % of the spans between top and bottom filled) and at
/// least `min_width` many. The shape stands on (or hangs from) `baseline`, the pixel row of
/// value 0, within 3 pixels in at least 80 % of its columns, and in at least 80 % of those
/// that are higher than `thinnest`, of which there are at least two: a curve that runs along
/// the zero line stands on it too, but does not where it rises. One that does not stand is
/// [`Shape::Floating`]. Specks under 4 pixels are ignored.
///
/// The value of a column is at its end away from the baseline: the top above it, the bottom
/// below it. An area with values of both signs is therefore read as one curve.
///
/// Called for what is not a set of bars: an area that is level over most of its width looks
/// like a wide bar and a stepped one like a histogram, and both are read as those.
pub(crate) fn shape(
    labels: &Labels,
    baseline: f64,
    min_width: f64,
    thinnest: f64,
) -> Option<Shape> {
    let Colour {
        columns: found,
        pixels,
        closeness,
    } = colour_columns(labels);
    let spans: u64 = found.iter().map(|c| u64::from(c.bottom - c.top + 1)).sum();
    #[expect(clippy::cast_precision_loss, reason = "pixel and column counts")]
    let (solid, wide) = (
        pixels as f64 >= 0.9 * spans as f64,
        found.len() as f64 >= min_width,
    );
    if found.is_empty() || !solid || !wide {
        return None;
    }
    // Per column: its value's pixel, whether it stands on the baseline, whether it is high.
    let edge: Vec<(PixelPoint, bool, bool)> = found
        .iter()
        .map(|column| {
            let (top, bottom) = (f64::from(column.top), f64::from(column.bottom) + 1.0);
            let (outer, inner) = if (top - baseline).abs() >= (bottom - baseline).abs() {
                (top, bottom)
            } else {
                (bottom, top)
            };
            let point = PixelPoint {
                x: f64::from(column.x) + 0.5,
                y: outer,
                closeness,
                interpolated: false,
            };
            (
                point,
                (inner - baseline).abs() <= LEVEL,
                bottom - top > thinnest,
            )
        })
        .collect();
    let count = |f: fn(&(PixelPoint, bool, bool)) -> bool| edge.iter().filter(|e| f(e)).count();
    let high = count(|e| e.2);
    let stands = high >= 2
        && share(count(|e| e.1), edge.len()) >= STANDING
        && share(count(|e| e.1 && e.2), high) >= STANDING;
    if !stands {
        return Some(Shape::Floating(found));
    }
    Some(Shape::Area(trimmed(
        edge.into_iter().map(|(point, ..)| point).collect(),
    )))
}

/// Whether a floating shape is a band that lies on another series: in at least 80 % of its
/// columns a pixel of another series (`other`) is within 3 rows below or above it, and its
/// middle column is higher than `thinnest`. The outline of an area lies on the area's fill too,
/// but it is only as high as a curve. A band has no gaps (at most a tenth of its width), unlike
/// the upper parts of stacked bars.
pub(crate) fn lies_on(columns: &[Column], thinnest: f64, other: impl Fn(u32, u32) -> bool) -> bool {
    let mut heights: Vec<u32> = columns.iter().map(|c| c.bottom - c.top + 1).collect();
    heights.sort_unstable();
    let high = heights
        .get(heights.len() / 2)
        .is_some_and(|&h| f64::from(h) > thinnest);
    let touching = |row: &dyn Fn(&Column, u32) -> Option<u32>| {
        let count = columns
            .iter()
            .filter(|c| (1..=3).any(|d| row(c, d).is_some_and(|y| other(c.x, y))))
            .count();
        share(count, columns.len()) >= STANDING
    };
    let unbroken = share(columns.len(), width(columns)) >= UNBROKEN;
    high && unbroken
        && (touching(&|c, d| c.bottom.checked_add(d)) || touching(&|c, d| c.top.checked_sub(d)))
}

/// The most columns taken off each end of an edge.
const END_COLUMNS: usize = 4;

/// The edge without the columns at its two ends that do not fit their neighbours. There the
/// fill meets an axis or a tick, or its last column is only partly covered. A column stays when
/// its step to the next one is at most 3 pixels more than the largest step in the 8 columns
/// after it, so the steep end of an area is kept.
fn trimmed(mut edge: Vec<PixelPoint>) -> Vec<PixelPoint> {
    let cut = |edge: &[PixelPoint]| {
        let step = |i: usize| (edge[i].y - edge[i + 1].y).abs();
        if edge.len() < END_COLUMNS + 10 {
            return 0;
        }
        // The innermost of the outer steps that is out of line takes all outside it along.
        (0..END_COLUMNS)
            .rev()
            .find(|&i| {
                let usual = (i + 1..i + 9).map(step).fold(0.0_f64, f64::max);
                step(i) > usual + LEVEL
            })
            .map_or(0, |i| i + 1)
    };
    let first = cut(&edge);
    edge.drain(..first);
    edge.reverse();
    let last = cut(&edge);
    edge.drain(..last);
    edge.reverse();
    edge
}

/// The edge sampled every `window` columns. Where a window's columns lie within 3 pixels of each
/// other it gives their mean, as the averaging window does for a curve. Where the edge is
/// steeper it gives one column as it is: the turning point, if the edge turns within the
/// window, else the middle one. A mean would cut the tips off.
pub(crate) fn sampled(edge: &[PixelPoint], window: usize) -> Vec<PixelPoint> {
    let window = window.max(1);
    let mut start = 0;
    edge.chunks(window)
        .filter_map(|columns| {
            let from = start;
            start += columns.len();
            let rows = columns.iter().map(|p| p.y);
            let low = rows.clone().fold(f64::INFINITY, f64::min);
            let high = rows.fold(f64::NEG_INFINITY, f64::max);
            if high - low <= LEVEL {
                return mean(columns);
            }
            // A turning point is as high or as low as any column of the window or beside it.
            let beside = &edge[from.saturating_sub(1)..(start + 1).min(edge.len())];
            let low = beside.iter().map(|p| p.y).fold(low, f64::min);
            let high = beside.iter().map(|p| p.y).fold(high, f64::max);
            let at = (from..start)
                .find(|&i| edge[i].y <= low || edge[i].y >= high)
                .unwrap_or(from + columns.len() / 2);
            edge.get(at).copied()
        })
        .collect()
}

/// Whether `colour` is what a grey line gives that shows through a half transparent fill: the
/// fill's colour, darker by the same amount in every channel (within 4).
pub(crate) fn shows_through(colour: [u8; 3], fill: [u8; 3]) -> bool {
    let darker: Vec<i16> = fill
        .iter()
        .zip(colour)
        .map(|(f, c)| i16::from(*f) - i16::from(c))
        .collect();
    let (low, high) = darker
        .iter()
        .fold((i16::MAX, i16::MIN), |(l, h), d| (l.min(*d), h.max(*d)));
    low > 0 && high - low <= 4
}

/// Whether the components are nothing but straight lines along the axes, at most `width`
/// pixels thick.
pub(crate) fn straight_lines(labels: &Labels, width: f64) -> bool {
    labels
        .components
        .iter()
        .filter(|c| c.pixels >= 4)
        .all(|c| f64::from(c.width().min(c.height())) <= width)
}

/// The edge at the horizontal position `x`: the mean of the columns within `width / 2`, or
/// `None` where the area has none.
pub(crate) fn at(edge: &[PixelPoint], x: f64, width: f64) -> Option<PixelPoint> {
    let near: Vec<PixelPoint> = edge
        .iter()
        .filter(|p| (p.x - x).abs() <= width / 2.0)
        .copied()
        .collect();
    mean(&near)
}

fn mean(points: &[PixelPoint]) -> Option<PixelPoint> {
    if points.is_empty() {
        return None;
    }
    #[expect(clippy::cast_precision_loss, reason = "column counts")]
    let n = points.len() as f64;
    let sum = |f: fn(&PixelPoint) -> f64| points.iter().map(f).sum::<f64>() / n;
    Some(PixelPoint {
        x: sum(|p| p.x),
        y: sum(|p| p.y),
        closeness: sum(|p| p.closeness),
        interpolated: false,
    })
}

/// Whether a curve runs along an area's edge: at least 80 % of its points that lie over the
/// area are within `width` pixels of the edge. Then the two are one series, drawn with an
/// outline.
pub(crate) fn outlines(curve: &[[f64; 2]], edge: &[PixelPoint], width: f64) -> bool {
    let over: Vec<f64> = curve
        .iter()
        .filter_map(|[x, y]| Some((at(edge, *x, width)?.y - y).abs()))
        .collect();
    let along = over.iter().filter(|d| **d <= width).count();
    !over.is_empty() && share(along, over.len()) >= 0.8 && share(over.len(), curve.len()) >= 0.8
}

#[cfg(test)]
mod tests;
