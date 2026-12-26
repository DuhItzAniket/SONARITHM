// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Every command of the protocol has a sender in the UI and every event a reader (F-239).
// `spec_quick`, `live_start` and the profiles were built and tested in the app core while no
// control reached them, and no test noticed: the E2E mock host lets a test do what a user
// cannot. This reads the code the app really loads: the modules that `main.tsx` imports,
// so neither the mock host, nor the smoke run, nor a module nothing imports counts.
//
// What has no sender or reader on purpose, or not yet, is listed below with the reason and
// the task that owns it. An entry that is no longer needed fails the test, so the lists
// always say what is really missing.
//
// It cannot see everything: a sender in a function that nothing calls still counts, and so
// does a command whose control covers only part of what it is for.
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { BINARY_COMMANDS, EVENT_CHANNELS, REPLY_KINDS } from "@sonarithm/ipc";
import ts from "typescript";

interface Unreached {
  /**
   * `gap`: a user is missing something, and the owner's work ends the entry.
   * `deliberate`: nobody is missing anything.
   */
  readonly kind: "gap" | "deliberate";
  readonly reason: string;
  /** The task in the implementation plan that owns it. */
  readonly owner: string;
}

const gap = (owner: string, reason: string): Unreached => ({
  kind: "gap",
  owner,
  reason,
});
const deliberate = (owner: string, reason: string): Unreached => ({
  kind: "deliberate",
  owner,
  reason,
});

/** Commands that no code of the UI sends. */
const NO_SENDER: Readonly<Record<string, Unreached>> = {
  profile_flip_polarity: gap(
    "B03-T08",
    "SDR-15: a polarity flip is not remembered for the next spec or project.",
  ),
  profile_list: gap(
    "B03-T08",
    "SDR-38: the presets and the user's profiles are nowhere to be seen.",
  ),
  profile_activate: gap(
    "B03-T08",
    "SDR-38: no profile or preset can be chosen.",
  ),
  profile_save: gap(
    "B03-T08",
    "SDR-38, A11Y-12: preferred timbre, range, rate, marks and the order of the parts of an announcement cannot be set.",
  ),
  profile_get: gap("B03-T08", "A profile's contents cannot be read."),
  profile_import: gap(
    "B03-T08",
    "A profile from another computer or a teacher cannot be used.",
  ),
  profile_export: gap(
    "B03-T08",
    "A profile cannot be taken to another computer.",
  ),
  live_start: gap("B06-T06", "A live stream cannot be heard."),
  live_stop: gap("B06-T06", "Follows live_start."),
  transport_set_speed: gap(
    "B01-T05",
    "FR-050: playback cannot be made slower or faster.",
  ),
  settings_notices: gap(
    "B01-T08",
    "What happened to the settings at the start waits in the app core and is never shown: a damaged file, one from a newer version, or keys that were refused.",
  ),
  job_list: deliberate(
    "B01-T01",
    "The export dialog follows its job by job_progress and job_done.",
  ),
  job_status: deliberate(
    "B01-T01",
    "The export dialog follows its job by job_progress and job_done.",
  ),
  stream_pause: deliberate(
    "B06-T06",
    "stream_set sends both flags at once, so changing one never lifts the other.",
  ),
  stream_resume: deliberate("B06-T06", "As stream_pause."),
  stream_hide: deliberate("B06-T06", "As stream_pause."),
  corrections_get: deliberate(
    "C02-T11",
    "The Points tab reads chart_points, which has each point's corrections.",
  ),
  corrections_apply: deliberate(
    "C02-T11",
    "The Points tab edits with chart_point_edit, which writes the correction itself.",
  ),
};

/** Events, and the meter frames, that no code of the UI reads. */
const NO_READER: Readonly<Record<string, Unreached>> = {
  settings_notice: gap(
    "B01-T08",
    "Settings that could not be saved, and keys that were refused, are never reported after the start. Events come only once the page has sent settings_notices.",
  ),
  live_notice: gap(
    "B06-T06",
    "A live window that cannot be played is never reported.",
  ),
  meters: gap(
    "B01-T04",
    "The output level and limiting are not shown, so nobody can see that sound is going out.",
  ),
  device_changed: deliberate(
    "B01-T05",
    "The app core says it and the clock event carries the new state.",
  ),
  audio_failed: deliberate(
    "B01-T05",
    "The app core says it as an error and the clock event carries the new state.",
  ),
  playback_finished: deliberate(
    "B01-T05",
    "The clock event carries the stopped state.",
  ),
};

const APP = fileURLToPath(new URL("../", import.meta.url));
const PLAN = new URL(
  "../../../docs/planning/implementation-plan.md",
  import.meta.url,
);

/** Not a control of the user's: the host's smoke run, which `main.tsx` also imports. */
const NOT_THE_UI = new Set([join(APP, "src/smoke.ts")]);

/** The connection itself is in `@sonarithm/ipc`: it sends `hello`. */
const CLIENT = fileURLToPath(
  new URL("../../../packages/ipc/src/client.ts", import.meta.url),
);

function parse(file: string): ts.SourceFile {
  return ts.createSourceFile(
    file,
    readFileSync(file, "utf8"),
    ts.ScriptTarget.Latest,
    true,
    file.endsWith(".tsx") ? ts.ScriptKind.TSX : ts.ScriptKind.TS,
  );
}

function each(node: ts.Node, visit: (node: ts.Node) => void): void {
  visit(node);
  ts.forEachChild(node, (child) => {
    each(child, visit);
  });
}

/** The modules a file loads, static and dynamic; a type-only import loads nothing. */
function importsOf(source: ts.SourceFile): string[] {
  const found: string[] = [];
  const add = (node: ts.Node | undefined) => {
    if (
      node !== undefined &&
      ts.isStringLiteral(node) &&
      node.text.startsWith(".")
    ) {
      found.push(join(dirname(source.fileName), node.text));
    }
  };
  each(source, (node) => {
    if (ts.isImportDeclaration(node)) {
      const typeOnly =
        node.importClause?.phaseModifier === ts.SyntaxKind.TypeKeyword;
      if (!typeOnly) add(node.moduleSpecifier);
    }
    if (ts.isExportDeclaration(node) && !node.isTypeOnly) {
      add(node.moduleSpecifier);
    }
    if (
      ts.isCallExpression(node) &&
      node.expression.kind === ts.SyntaxKind.ImportKeyword
    ) {
      add(node.arguments[0]);
    }
  });
  return found.filter((file) => /\.tsx?$/.test(file) && existsSync(file));
}

/** Every module of the UI that the app loads, starting at `main.tsx`. */
function loaded(): ts.SourceFile[] {
  const sources = new Map<string, ts.SourceFile>();
  const waiting = [join(APP, "src/main.tsx")];
  for (let file = waiting.pop(); file !== undefined; file = waiting.pop()) {
    if (sources.has(file) || NOT_THE_UI.has(file)) continue;
    const source = parse(file);
    sources.set(file, source);
    waiting.push(...importsOf(source));
  }
  return [...sources.values()];
}

/** The property `name` of an object literal, when its value is a string literal. */
function literalProperty(node: ts.Node, name: string): string | null {
  return ts.isPropertyAssignment(node) &&
    ts.isObjectLiteralExpression(node.parent) &&
    node.name.getText() === name &&
    ts.isStringLiteral(node.initializer)
    ? node.initializer.text
    : null;
}

/** The `case "…"` a node is in, or `null`. */
function caseOf(node: ts.Node): string | null {
  for (let at = node.parent; !ts.isSourceFile(at); at = at.parent) {
    if (ts.isCaseClause(at)) {
      return ts.isStringLiteral(at.expression) ? at.expression.text : null;
    }
  }
  return null;
}

/**
 * The commands `sources` send. A command is sent by an object `{ command: "…" }`, or by a
 * string passed to a function in a file that sends `{ command }`. One made in a
 * `case "…"`, as the transport's intents are, is sent only if another module makes an
 * object of that kind: `transport_set_speed` had a case that nothing used.
 */
function sentBy(sources: readonly ts.SourceFile[]): Set<string> {
  const kinds = new Map<string, Set<string>>();
  for (const source of sources) {
    each(source, (node) => {
      const kind = literalProperty(node, "kind");
      if (kind === null) return;
      kinds.set(kind, (kinds.get(kind) ?? new Set()).add(source.fileName));
    });
  }
  const madeElsewhere = (kind: string, file: string) =>
    [...(kinds.get(kind) ?? [])].some((other) => other !== file);
  const sent = new Set<string>();
  for (const source of sources) {
    const forwards: ts.Node[] = [];
    const passed: string[] = [];
    each(source, (node) => {
      if (
        ts.isShorthandPropertyAssignment(node) &&
        node.name.text === "command"
      ) {
        forwards.push(node);
      }
      if (ts.isCallExpression(node)) {
        passed.push(
          ...node.arguments.filter(ts.isStringLiteral).map(({ text }) => text),
        );
      }
      const command = literalProperty(node, "command");
      if (command === null) return;
      const kind = caseOf(node);
      if (kind === null || madeElsewhere(kind, source.fileName)) {
        sent.add(command);
      }
    });
    if (forwards.length > 0) for (const text of passed) sent.add(text);
  }
  return sent;
}

/** The events `sources` read, by comparing `….event`, and `meters` if frames are read. */
function readBy(sources: readonly ts.SourceFile[]): Set<string> {
  const read = new Set<string>();
  const isEvent = (node: ts.Node) =>
    ts.isPropertyAccessExpression(node) && node.name.text === "event";
  for (const source of sources) {
    each(source, (node) => {
      if (
        ts.isBinaryExpression(node) &&
        isEvent(node.left) &&
        ts.isStringLiteral(node.right)
      ) {
        read.add(node.right.text);
      }
      if (ts.isSwitchStatement(node) && isEvent(node.expression)) {
        for (const clause of node.caseBlock.clauses) {
          if (ts.isCaseClause(clause) && ts.isStringLiteral(clause.expression))
            read.add(clause.expression.text);
        }
      }
      if (
        ts.isCallExpression(node) &&
        ts.isPropertyAccessExpression(node.expression) &&
        node.expression.name.text === "meters"
      ) {
        read.add("meters");
      }
    });
  }
  return read;
}

const APP_SOURCES = loaded();
const COMMANDS = [...Object.keys(REPLY_KINDS), ...BINARY_COMMANDS].sort();
const EVENTS = [...Object.keys(EVENT_CHANNELS), "meters"].sort();

/** Compares what is reached with the protocol and an allow list, and says what to do. */
function check(
  what: "sender" | "reader",
  all: readonly string[],
  reached: ReadonlySet<string>,
  allowed: Readonly<Record<string, Unreached>>,
): void {
  const missing = all.filter(
    (name) => !reached.has(name) && !Object.hasOwn(allowed, name),
  );
  assert.deepEqual(
    missing,
    [],
    `No ${what} in the UI. Add one, or list it here with a reason and an owner.`,
  );
  const stale = Object.keys(allowed).filter(
    (name) => reached.has(name) || !all.includes(name),
  );
  assert.deepEqual(
    stale,
    [],
    `These have a ${what} now, or left the protocol: delete their entries here.`,
  );
}

test("f_239 every command of the protocol has a sender in the UI", () => {
  check("sender", COMMANDS, sentBy([...APP_SOURCES, parse(CLIENT)]), NO_SENDER);
});

test("f_239 every event of the protocol has a reader in the UI", () => {
  check("reader", EVENTS, readBy(APP_SOURCES), NO_READER);
});

test("f_239 each entry names a task of the implementation plan and a reason", () => {
  const plan = readFileSync(PLAN, "utf8");
  for (const [name, { owner, reason }] of [
    ...Object.entries(NO_SENDER),
    ...Object.entries(NO_READER),
  ]) {
    assert.match(owner, /^[A-D]\d\d-T\d\d$/, name);
    assert.ok(plan.includes(`| ${owner} |`), `${name}: ${owner} is no task`);
    assert.ok(reason.trim().endsWith("."), `${name}: a reason in words`);
  }
});

test("f_239 the modules read are the app's own", () => {
  const files = APP_SOURCES.map(({ fileName }) =>
    relative(APP, fileName).replaceAll("\\", "/"),
  );
  // Also what loads on demand, which only a dynamic import names.
  for (const file of ["src/app/App.tsx", "src/spec/SpecEditor.tsx"]) {
    assert.ok(files.includes(file), file);
  }
  assert.deepEqual(
    files.filter((file) => file.includes("/e2e/") || file.includes("smoke")),
    [],
  );
});

test("f_239 a type, a comparison or an unused case is not a sender", () => {
  const file = (name: string, text: string) =>
    ts.createSourceFile(name, text, ts.ScriptTarget.Latest, true);
  const machine = file(
    "machine.ts",
    `type Sent = { command: "typed" };
     // { command: "commented" }
     if (last === "compared") stop();
     function requestFor(intent) {
       switch (intent.kind) {
         case "play": return { command: "used" };
         case "speed": return { command: "unused" };
       }
     }`,
  );
  const bar = file(
    "bar.ts",
    `intend({ kind: "play" });
     const step = (command) => client.call({ command });
     step("forwarded");`,
  );
  assert.deepEqual([...sentBy([machine, bar])].sort(), ["forwarded", "used"]);
  const reader = file(
    "reader.ts",
    `type Read = "typed";
     if (event.event === "compared") show();
     switch (event.event) { case "switched": show(); }
     client.subscribe("subscribed", show);`,
  );
  assert.deepEqual([...readBy([reader])].sort(), ["compared", "switched"]);
});
