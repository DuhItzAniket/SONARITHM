// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests")]

use serde_json::json;
use sonarithm_core::Diagnostic;

use super::super::colour::{ColourFilter, Mask};
use super::super::components::{Labels, label};
use super::super::extract::read_raster;
use super::super::lines::Search;
use super::super::marks::bars;
use super::super::{PixelRect, Raster};
use super::{Shape, is_level, shape};
use crate::budget::Work;
use crate::model::{ChartData, ChartType};

const BLUE: [u8; 3] = [76, 120, 168];
const ORANGE: [u8; 3] = [245, 133, 24];
const WIDTH: u32 = 400;
const HEIGHT: u32 = 200;
/// The row of value 0; a pixel is one unit.
const ZERO: u32 = 150;

/// A white image; `paint(x)` gives the rows to fill in column `x`, each with its colour, the
/// later over the earlier.
fn image(paint: impl Fn(u32) -> Vec<(std::ops::Range<u32>, [u8; 3])>) -> Raster {
    let mut pixels = vec![[255_u8; 3]; (WIDTH * HEIGHT) as usize];
    for x in 0..WIDTH {
        for (rows, colour) in paint(x) {
            for y in rows {
                pixels[(y * WIDTH + x) as usize] = colour;
            }
        }
    }
    Raster::from_rgb(WIDTH, HEIGHT, pixels).unwrap()
}

fn labels(raster: &Raster) -> Labels {
    let mask = Mask::default();
    let search = Search {
        raster,
        filter: ColourFilter::foreground(BLUE),
        area: PixelRect {
            min: [0.0, 0.0],
            max: [f64::from(WIDTH), f64::from(HEIGHT)],
        },
        mask: &mask,
    };
    label(&search, &mut Work::new(1_000_000_000)).unwrap()
}

/// The whole reader, with x from 0 to 400 and y from -50 to 150, a pixel a unit.
fn read(raster: &Raster) -> (Result<ChartData, Box<Diagnostic>>, Vec<Diagnostic>) {
    let calibration = serde_json::from_value(json!({
        "plotArea": { "min": [0, 0], "max": [WIDTH, HEIGHT] },
        "axes": {
            "x": { "kind": "linear", "anchors": [ { "at": [0, ZERO], "value": 0 }, { "at": [WIDTH, ZERO], "value": 400 } ] },
            "y": { "kind": "linear", "anchors": [ { "at": [0, ZERO], "value": 0 }, { "at": [0, 0], "value": 150 } ] }
        }
    }))
    .unwrap();
    let mut diagnostics = Vec::new();
    let chart = read_raster(
        raster,
        &calibration,
        None,
        &mut Work::new(1_000_000_000),
        &mut diagnostics,
    );
    (chart, diagnostics)
}

/// The height of a hill: 40 at the ends, 100 in the middle.
fn hill(x: u32) -> u32 {
    100 - x.abs_diff(200) * 60 / 200
}

#[test]
fn an_area_is_read_along_its_edge_and_is_no_bar() {
    let raster = image(|x| vec![(ZERO - hill(x)..ZERO, BLUE)]);
    let found = labels(&raster);
    assert_eq!(bars(&found, f64::from(ZERO), 1.5).len(), 0);
    let Some(Shape::Area(edge)) = shape(&found, f64::from(ZERO), 40.0, 6.0) else {
        panic!("not an area");
    };
    assert_eq!(edge.len(), WIDTH as usize);
    let (chart, diagnostics) = read(&raster);
    let chart = chart.unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(chart.chart_type, Some(ChartType::Area));
    assert_eq!(chart.series.len(), 1);
    assert!(chart.series[0].points.len() > 100);
}

#[test]
fn steep_parts_and_both_signs_stay_one_area() {
    // Up to 100, straight down to 50 below zero, and back.
    let value = |x: u32| -> i64 {
        match x {
            0..100 => i64::from(x),
            100..200 => 100 - (i64::from(x) - 100) * 3 / 2,
            200..210 => -50 + (i64::from(x) - 200) * 14,
            _ => 90 - (i64::from(x) - 210) / 4,
        }
    };
    let row = |x: u32| u32::try_from(i64::from(ZERO) - value(x)).unwrap();
    let raster = image(|x| vec![(row(x).min(ZERO)..row(x).max(ZERO), BLUE)]);
    let (chart, _) = read(&raster);
    let chart = chart.unwrap();
    assert_eq!(chart.chart_type, Some(ChartType::Area));
    let ys: Vec<f64> = chart.series[0].points.iter().filter_map(|p| p.y).collect();
    let (low, high) = ys
        .iter()
        .fold((f64::MAX, f64::MIN), |(l, h), y| (l.min(*y), h.max(*y)));
    assert!(
        (low + 50.0).abs() < 4.0 && (high - 100.0).abs() < 4.0,
        "{low} to {high}"
    );
}

#[test]
fn a_column_beside_an_axis_is_not_the_areas_end() {
    // The first two columns reach up to the top, as where a dark axis line touches the fill.
    let raster = image(|x| {
        let top = if x < 2 { 5 } else { ZERO - hill(x) };
        vec![(top..ZERO, BLUE)]
    });
    let Some(Shape::Area(edge)) = shape(&labels(&raster), f64::from(ZERO), 40.0, 6.0) else {
        panic!("not an area");
    };
    assert!((edge[0].x - 2.5).abs() < 1e-9 && (edge[0].y - f64::from(ZERO - hill(2))).abs() < 1.0);
    assert_eq!(edge.len(), WIDTH as usize - 2);
}

#[test]
fn a_histogram_and_a_rounded_bar_stay_bars() {
    let heights = [30, 80, 120, 60, 20];
    let histogram = image(|x| match heights.get((x / 60) as usize) {
        Some(height) => vec![(ZERO - height..ZERO, BLUE)],
        None => Vec::new(),
    });
    assert_eq!(bars(&labels(&histogram), f64::from(ZERO), 1.5).len(), 5);
    let (chart, _) = read(&histogram);
    assert_eq!(chart.unwrap().chart_type, Some(ChartType::Histogram));
    // Corners of 8 pixels on a bar of 60.
    let corner = |x: u32| -> u32 {
        [8, 4, 3, 2, 2, 1, 1, 0]
            .get(x as usize)
            .copied()
            .unwrap_or(0)
    };
    assert!(is_level((0..60).map(|x| 50 + corner(x.min(59 - x)))));
    assert!(!is_level((0..60).map(|x| 50 + x)));
}

#[test]
fn stacked_areas_give_no_values_and_a_warning() {
    let stack = |x: u32| {
        let lower = ZERO - hill(x) / 2;
        vec![
            (lower..ZERO, BLUE),
            (lower - hill(399 - x) / 3..lower, ORANGE),
        ]
    };
    let (chart, _) = read(&image(stack));
    assert_eq!(chart.unwrap_err().code.as_str(), "SNR-ENG-332");
    // A line beside the stack is still read.
    let green = [84, 162, 75];
    let (chart, diagnostics) = read(&image(|x| {
        let mut all = stack(x);
        all.push((10 + x / 40..13 + x / 40, green));
        all
    }));
    let chart = chart.unwrap();
    assert_eq!(chart.series.len(), 1);
    assert_eq!(chart.series[0].name, "Series 1");
    assert_eq!(chart.chart_type, Some(ChartType::Line));
    assert!(diagnostics.iter().any(|d| d.code.as_str() == "SNR-ENG-332"));
}

#[test]
fn an_area_with_an_outline_is_one_series() {
    let raster = image(|x| {
        let top = ZERO - hill(x);
        vec![
            (top..ZERO, [166, 189, 212]),
            (top - 1..top + 2, [200, 40, 40]),
        ]
    });
    let (chart, diagnostics) = read(&raster);
    let chart = chart.unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(chart.series.len(), 1);
    assert_eq!(chart.chart_type, Some(ChartType::Area));
}

#[test]
fn two_areas_side_by_side_are_both_read() {
    let raster = image(|x| {
        let colour = if x < 200 { BLUE } else { ORANGE };
        vec![(ZERO - hill(x)..ZERO, colour)]
    });
    let (chart, _) = read(&raster);
    let chart = chart.unwrap();
    assert_eq!(chart.series.len(), 2);
    assert_eq!(chart.chart_type, Some(ChartType::Area));
}

/// The middle of the values read, and the largest.
fn middle_and_top(chart: &ChartData) -> (f64, f64) {
    let mut ys: Vec<f64> = chart.series[0].points.iter().filter_map(|p| p.y).collect();
    ys.sort_by(f64::total_cmp);
    (ys[ys.len() / 2], ys[ys.len() - 1])
}

#[test]
fn an_area_that_is_level_over_much_of_its_width_keeps_its_height() {
    // 70 % at a height of 40, then a hill up to 100.
    let height = |x: u32| 40 + 60_u32.saturating_sub(x.abs_diff(340));
    let (chart, _) = read(&image(|x| vec![(ZERO - height(x)..ZERO, BLUE)]));
    let chart = chart.unwrap();
    assert_eq!(chart.chart_type, Some(ChartType::Area));
    let (middle, top) = middle_and_top(&chart);
    assert!(
        (middle - 40.0).abs() < 2.0 && (top - 100.0).abs() < 4.0,
        "{middle}, {top}"
    );
}

#[test]
fn a_line_that_runs_along_zero_stays_a_line() {
    // A line of 5 pixels at 0, with one hill of 70 columns up to 105: it is over the zero line
    // in more than four fifths of its columns, but not where it is high.
    let value = |x: u32| 105_u32.saturating_sub(x.abs_diff(200) * 3);
    let (chart, diagnostics) = read(&image(|x| {
        let y = ZERO - value(x);
        let below = if value(x) > 0 { 6 } else { 3 };
        vec![(y - 2..y + below, BLUE)]
    }));
    assert_eq!(chart.unwrap().chart_type, Some(ChartType::Line));
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
}

#[test]
fn the_upper_parts_of_stacked_bars_are_not_called_areas() {
    let (chart, diagnostics) = read(&image(|x| {
        if x % 50 >= 30 {
            return Vec::new();
        }
        let lower = ZERO - 30 - (x / 50) * 5;
        vec![
            (lower..ZERO, BLUE),
            (lower - 20 - (x / 50) * 6..lower, ORANGE),
        ]
    }));
    assert!(chart.is_ok());
    assert!(
        !diagnostics.iter().any(|d| d.code.as_str() == "SNR-ENG-332"),
        "{diagnostics:?}"
    );
}

#[test]
fn the_tips_of_a_steep_area_are_kept() {
    // Up and down between 10 and 110, 10 pixels a column: a mean over 4 columns would give
    // 90 to 100 at the tips.
    let height = |x: u32| 110 - (x % 20).abs_diff(10) * 10;
    let (chart, _) = read(&image(|x| vec![(ZERO - height(x)..ZERO, BLUE)]));
    let chart = chart.unwrap();
    assert_eq!(chart.chart_type, Some(ChartType::Area));
    let ys: Vec<f64> = chart.series[0].points.iter().filter_map(|p| p.y).collect();
    assert!(
        ys.iter().filter(|y| (**y - 110.0).abs() < 1.0).count() >= 18,
        "{ys:?}"
    );
    assert!(
        ys.iter().filter(|y| (**y - 10.0).abs() < 1.0).count() >= 18,
        "{ys:?}"
    );
}

#[test]
fn an_axis_that_shows_through_a_pale_area_is_no_series() {
    let fill = [166, 188, 212];
    let through = [106, 128, 152];
    let area = |x: u32| ZERO - hill(x)..ZERO;
    let (chart, _) = read(&image(|x| {
        vec![(area(x), fill), (ZERO - 20..ZERO - 19, through)]
    }));
    let chart = chart.unwrap();
    assert_eq!(chart.series.len(), 1);
    assert_eq!(chart.chart_type, Some(ChartType::Area));
    // A curve in that very colour is one.
    let (chart, _) = read(&image(|x| {
        vec![
            (area(x), fill),
            (ZERO - 5 - x / 8..ZERO - 2 - x / 8, through),
        ]
    }));
    assert_eq!(chart.unwrap().series.len(), 2);
}
