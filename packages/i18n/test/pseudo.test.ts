// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The pseudo-locale check in the UI package (B02-T08, NFR-09): every message renders as
// one marked message, and the check catches seeded concatenated, hard-coded and truncated
// strings, as in crates/sonarithm-i18n/tests/pseudo.rs.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  PSEUDO_LOCALE,
  SOURCE_LOCALE,
  checkPseudo,
  createLocalizer,
} from "../src/index.ts";
import type { MessageArgs } from "../src/index.ts";
import { catalogueSources, messageIds } from "./catalogue.ts";

const english = catalogueSources(SOURCE_LOCALE);
const pseudo = createLocalizer(PSEUDO_LOCALE, english);

function sampleArgs(style: string): MessageArgs {
  return {
    value: { number: 28.7, minimumFractionDigits: 1, maximumFractionDigits: 1 },
    style,
    count: { number: 3 },
    index: { number: 2 },
    total: { number: 5 },
    // Descriptions (C05-T05): selectors, then values that come worded.
    title: "41",
    length: "42",
    experiment: "other",
    qualified: "yes",
    tones: "43",
    glides: "44",
    sounds: "45",
    channel: "pitch",
    of: { number: 10 },
    values: { number: 10 },
    heard: "46",
    mean: "47",
    median: "48",
    spread: "49",
    direction: "rising",
    start: "50",
    what: "51",
    op: "filter",
    rowsBefore: { number: 20 },
    rowsAfter: { number: 12 },
    // The correction view (C02-T11).
    shown: { number: 4 },
    applies: { number: 3 },
    rows: { number: 12 },
    conflicts: { number: 1 },
    duplicates: { number: 0 },
    point: "29",
    next: "30",
    unit: "furlongs",
    // Data arguments have no letters, so the test sees only catalogue text.
    text: "12.5",
    first: "1",
    rest: "2",
    from: "3",
    to: "4",
    qualifier: "5",
    confidence: { number: 0.82 },
    key: "↓",
    kind: "point",
    detail: "7",
    class: "cv_estimate",
    share: "all",
    mix: "17",
    x: "18",
    axis: "x",
    // A translated axis name (the calibration dialog, C02-T10).
    axisLabel: "28",
    included: "yes",
    edge: "last",
    reason: "one-series",
    points: { number: 146 },
    exact: { number: 0 },
    calibrated: { number: 0 },
    estimated: { number: 146 },
    hours: { number: 14 },
    minutes: { number: 2 },
    seconds: { number: 11 },
    date: "6",
    year: { number: 5_881_580 },
    era: "bc",
    time: "7",
    field: "8",
    // Columns whose numbers could be read two ways (F-254).
    more: { number: 2 },
    series: "9",
    range: "10",
    low: { number: 400 },
    high: { number: 1400 },
    polarity: "positive",
    mode: "analysis",
    ticks: "yes",
    reference: "yes",
    name: "11",
    // The open data (B05-T09): a list of file names.
    names: "29",
    current: "yes",
    saved: "yes",
    state: "on",
    side: "above",
    stream: "13",
    event: "14",
    problem: "17",
    before: "yes",
    lifted: "yes",
    better: "yes",
    condition: "15",
    device: "16",
    paused: "yes",
    // Functions (function.ftl): the label is a catalogue message, the rest data.
    label: "19",
    y: "20",
    end: "21",
    expr: "22",
    min: "23",
    max: "24",
    grid: "25",
    gap: "26",
    counts: "26",
    found: "40",
    summary: "37",
    why: "not-searched",
    // Help and Find (keyboard §5.17, §5.18): the key is data.
    place: "38",
    limit: { number: 2 },
    primary: "39",
    step: "27",
    // The query menu's statistics (C05-T06).
    statistic: "mean",
    ties: "28",
    others: { number: 2 },
    missing: { number: 2 },
    // The audification calculator's spoken summary (C03-T08b).
    k: { number: 2200 },
    audibleLow: { number: 40 },
    audibleHigh: { number: 20000 },
    // The chart explorer's toggles (B03-T09).
    modality: "speech",
    way: "sound",
    project: "yes",
    // Profiles (B05-T10): a setting and its value are catalogue text.
    setting: "41",
    actual: "42",
    by: "you",
    speech: "off",
    position: { number: 2 },
    says: "higher",
    copied: "yes",
    file: "43",
    on: "yes",
    // The musical settings of the inspector (C04-T09).
    pitches: { number: 9 },
    percent: { number: 15 },
    cents: { number: 165 },
    sharp: "44",
    flat: "45",
    // Mode changes (B05-T06).
    quantized: "yes",
    verbosity: "verbose",
    // The query answers (B03-T09).
    span: "19",
    // Preferences › Keyboard (B03-T09).
    keys: "20",
    // The tutorial (tutorial.ftl): the keys are data.
    play: "41",
    stop: "42",
    month: { number: 7 },
    was: { number: 21 },
    said: { number: 18 },
    round: { number: 2 },
    rounds: { number: 5 },
    explorer: "43",
    rule: "reserved",
    // Mapping suggestions (suggest.ftl, C05-T09): rule IDs and a concept are data.
    rules: "41",
    concept: "42",
    votesUp: { number: 9 },
    votesDown: { number: 8 },
    votesNone: { number: 2 },
    other: "21",
    // Applying k to a track (C03-T08c): the track id is data.
    track: "31",
    // The data table (B04-T05): the row a person is still on.
    row: { number: 3 },
    // Find in the table (keyboard §5.18).
    where: "field",
    wrapped: "forward",
    // The playback speed (FR-050).
    speed: { number: 1.5 },
    // The spec editor (B05-T03).
    errors: { number: 2 },
    warnings: { number: 1 },
    notes: { number: 4 },
    severity: "23",
    line: { number: 4 },
    column: { number: 12 },
    // `label` is shared with the function messages above.
    cause: "24",
    duration: "25",
    // The export dialog (B05-T05).
    rate: "23",
    loudness: "24",
    cues: "25",
    message: "33",
    // Live streams (B06-T06): the target and topic are data.
    transport: "websocket",
    target: "28",
    topic: "29",
    connection: "connected",
    notices: "active",
    received: { number: 1234 },
    invalid: { number: 2 },
    // A network file's host is data; a failed control names its action (B06-T06 review).
    host: "30",
    action: "pause",
    // Choose what to hear: whether it replaces a spec.
    replaces: "yes",
    audify: "yes",
    at: "4",
    restored: "yes",
    // Notices about the settings: the command names come from the catalogue.
    kept: "yes",
    commands: "32",
  };
}

test("nfr_09 every message passes the pseudo-locale check", () => {
  const ids = messageIds(english);
  assert.ok(ids.length > 0);
  for (const id of ids) {
    for (const style of ["symbol", "terse", "verbose"]) {
      const text = pseudo.format(id, sampleArgs(style));
      assert.equal(checkPseudo(text), null, `${id}: ${text}`);
      assert.doesNotMatch(text.replaceAll("furlongs", ""), /[A-Za-z]/, id);
    }
  }
});

test("nfr_09 pseudo check catches a seeded concatenated string", () => {
  const count = pseudo.format("common-point-count", { count: { number: 3 } });
  const position = pseudo.format("common-position", {
    index: { number: 2 },
    total: { number: 5 },
  });
  assert.equal(checkPseudo(`${count}, ${position}`), "concatenated");
  assert.equal(checkPseudo(`Series: ${count}`), "concatenated");
});

test("nfr_09 pseudo check catches hard-coded and truncated strings", () => {
  assert.equal(checkPseudo("Stop all audio"), "unmarked");
  const text = pseudo.format("ui-stop-all-audio");
  assert.equal(checkPseudo(Array.from(text).slice(0, 8).join("")), "truncated");
  assert.equal(checkPseudo("⟦a ⟦b~⟧~~⟧"), null);
});
