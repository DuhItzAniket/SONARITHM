// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The notices about the settings (ADR-0017 "Settings notices"): the app core gives each once,
// so none may be lost to a repeated mount or to an event that comes before the reply.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

import { SOURCE_LOCALE, createLocalizer } from "@sonarithm/i18n";
import type {
  Client,
  Event,
  SettingsNotice,
  SettingsNoticeInfo,
} from "@sonarithm/ipc";

import {
  aboutOwnSettings,
  noticesOf,
  noticeSpeech,
  noticeText,
} from "../src/settings/notices.ts";

const locales = new URL(
  "../../../crates/sonarithm-i18n/locales/en-US/",
  import.meta.url,
);
const t = createLocalizer(
  SOURCE_LOCALE,
  readdirSync(locales)
    .filter((name) => name.endsWith(".ftl"))
    .sort()
    .map((name) => readFileSync(new URL(name, locales), "utf8")),
);

const info = (notice: SettingsNotice): SettingsNoticeInfo => ({
  error: {
    code: "SNR-APP-011",
    message: "C:/private",
    hint: null,
    pointer: null,
  },
  notice,
});

/** An app core that answers `settings_notices` when the test says so. */
function core() {
  const order: string[] = [];
  let send: (event: Event) => void = () => undefined;
  let settle: {
    resolve: (reply: unknown) => void;
    reject: (error: Error) => void;
  } | null = null;
  const client = {
    subscribe: (channel: string, handler: (event: Event) => void) => {
      order.push(`subscribe ${channel}`);
      send = handler;
      return () => undefined;
    },
    call: ({ command }: { command: string }) => {
      order.push(command);
      return new Promise((resolve, reject) => {
        settle = { resolve, reject };
      });
    },
  } as unknown as Client;
  return {
    client,
    order,
    event: (notice: SettingsNotice) => {
      send({ event: "settings_notice", ...info(notice) });
    },
    reply: async (notices: readonly SettingsNotice[]) => {
      settle?.resolve({
        reply: "settings_notices",
        notices: notices.map(info),
      });
      await new Promise((resolve) => setTimeout(resolve, 0));
    },
    refuse: async () => {
      settle?.reject(new Error("no"));
      await new Promise((resolve) => setTimeout(resolve, 0));
    },
  };
}

const RESET: SettingsNotice = {
  kind: "reset",
  kept: true,
  keptAs: "settings.damaged.json",
};

test("f239 the page listens before it asks, and asks once however often it mounts", async () => {
  const { client, order, reply } = core();
  const first: string[] = [];
  const second: string[] = [];
  // React mounts, unmounts and mounts again in development, all before the reply.
  const stop = noticesOf(client).listen((n) => first.push(n.kind));
  stop();
  noticesOf(client).listen((n) => second.push(n.kind));
  assert.deepEqual(order, ["subscribe app", "settings_notices"]);
  await reply([RESET, { kind: "project_keys" }]);
  assert.equal(first.length, 0);
  assert.deepEqual(second, ["reset", "project_keys"]);
});

test("f239 an event before the reply comes after it, and one between listeners waits", async () => {
  const { client, event, reply } = core();
  const seen: string[] = [];
  const stop = noticesOf(client).listen((n) => seen.push(n.kind));
  event({ kind: "not_saved" });
  assert.equal(seen.length, 0);
  await reply([RESET]);
  assert.deepEqual(seen, ["reset", "not_saved"]);
  stop();
  event({ kind: "newer" });
  noticesOf(client).listen((n) => seen.push(n.kind));
  assert.deepEqual(seen, ["reset", "not_saved", "newer"]);
  event({ kind: "unreadable" });
  assert.equal(seen.at(-1), "unreadable");
});

test("f239 events still count when the app core refuses the command", async () => {
  const { client, event, refuse } = core();
  const seen: string[] = [];
  noticesOf(client).listen((n) => seen.push(n.kind));
  await refuse();
  event({ kind: "not_saved" });
  assert.deepEqual(seen, ["not_saved"]);
});

test("f239 each kind has its sentence, with command names and never a path or an ID", () => {
  assert.match(noticeText(t, RESET), /was kept as settings\.damaged\.json\.$/);
  const lost = { kept: false, keptAs: null } as const;
  assert.match(
    noticeText(t, { kind: "restored", ...lost }),
    /last good copy .* last only until SONARITHM closes\.$/,
  );
  assert.match(noticeText(t, { kind: "newer" }), /newer version/);
  assert.match(noticeText(t, { kind: "unreadable" }), /could not be read/);
  assert.match(noticeText(t, { kind: "not_saved" }), /could not be saved/);
  assert.equal(
    noticeText(t, {
      kind: "keys_refused",
      source: "settings",
      commands: ["transport.loop"],
    }),
    "This command lost its own keys, because the keys are reserved: Loop on or off. Set new keys in Preferences, Keyboard.",
  );
  assert.match(
    noticeText(t, {
      kind: "keys_refused",
      source: "profile",
      commands: ["transport.loop", "transport.stopAll"],
    }),
    /^These commands lost .*: Loop on or off and Stop all audio\. /,
  );
});

test("f239 what the user lost is an error; a project's unused keys are not", () => {
  for (const notice of [
    RESET,
    { kind: "not_saved" },
    { kind: "newer" },
  ] as const) {
    assert.equal(aboutOwnSettings(notice), true);
    assert.deepEqual(
      [noticeSpeech(t, notice).error, noticeSpeech(t, notice).assertive],
      [true, false],
    );
  }
  assert.equal(aboutOwnSettings({ kind: "project_keys" }), false);
  assert.equal(noticeSpeech(t, { kind: "project_keys" }).error, undefined);
});
