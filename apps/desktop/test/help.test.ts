// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Context help (F1; KB-09, A11Y-30; keyboard-and-navigation §5.17): every topic has its
// texts, names only commands that exist, and F1 opens over a dialog but not over a menu.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { createLocalizer } from "@sonarithm/i18n";

import { REGIONS } from "../src/app/frame/regions.ts";
import { DEFAULT_KEYMAP } from "../src/commands/keymap.ts";
import { CommandRegistry } from "../src/commands/registry.ts";
import type { ActiveScopes } from "../src/commands/scopes.ts";
import { HELP, worksAt } from "../src/help/topics.ts";

const t = createLocalizer("en-US", [
  readFileSync(
    new URL(
      "../../../crates/sonarithm-i18n/locales/en-US/ui.ftl",
      import.meta.url,
    ),
    "utf8",
  ),
]);
const topics = Object.entries(HELP);

test("kb_09_every_help_topic_has_a_name_a_text_and_its_keys", () => {
  for (const [topic, { keys = [], commands = [] }] of topics) {
    // `format` throws for a missing message.
    assert.notEqual(t.format(`ui-help-${topic}`), "");
    assert.match(
      t.format(`ui-help-${topic}-about`, { limit: { number: 200 } }),
      /\.$/,
      topic,
    );
    for (const { key, does } of keys) {
      assert.notEqual(t.format(key, { primary: "Ctrl" }), "");
      assert.notEqual(t.format(does), "");
    }
    for (const id of commands) {
      assert.ok(
        DEFAULT_KEYMAP.some((spec) => spec.id === id),
        `${topic}: ${id}`,
      );
    }
  }
});

test("kb_09_a_key_that_works_only_elsewhere_is_not_shown", () => {
  const shown = (topic: keyof typeof HELP, id: string) => {
    const spec = DEFAULT_KEYMAP.find((s) => s.id === id);
    assert.ok(spec !== undefined && HELP[topic].commands?.includes(id));
    return worksAt(spec.scope, HELP[topic].scope);
  };
  assert.equal(shown("transport", "transport.playPause"), true);
  // Shift+Up, Shift+Down and R are the explorer's.
  assert.equal(shown("transport", "transport.faster"), false);
  assert.equal(shown("transport", "transport.slower"), false);
  assert.equal(shown("announcements", "nav.repeat"), false);
  assert.equal(worksAt("explorer", HELP.explorer.scope), true);
});

test("kb_09_every_region_is_a_topic", () => {
  for (const region of REGIONS) {
    assert.ok(Object.hasOwn(HELP, region), region);
  }
});

test("kb_09_help_opens_over_a_dialog_and_not_over_a_menu", () => {
  const registry = new CommandRegistry(DEFAULT_KEYMAP, "windows");
  for (const { id } of DEFAULT_KEYMAP) {
    registry.register(id, { run: () => undefined });
  }
  const overlay = (modal: boolean): ActiveScopes => ({
    scopes: ["overlay", "global"],
    typing: true,
    modal,
  });
  assert.equal(registry.resolve("F1", overlay(true))?.id, "help.context");
  assert.equal(registry.resolve("F1", overlay(false)), null);
  // Everything else still waits until the dialog closes.
  assert.equal(registry.resolve("Shift+F1", overlay(true)), null);
  assert.equal(registry.resolve("F6", overlay(true)), null);
  assert.equal(registry.resolve("Ctrl+F", overlay(true)), null);
  // The explorer has its own command for the same key.
  assert.equal(
    registry.resolve("F1", {
      scopes: ["explorer", "region", "global"],
      typing: false,
    })?.id,
    "help.explorer",
  );
});
