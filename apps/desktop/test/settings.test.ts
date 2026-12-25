// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Commands that change the settings take turns, and a save changes only its own setting
// (F-235).
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

import type { Client, Settings } from "@sonarithm/ipc";

import { changeSettings, inTurn } from "../src/preferences/settings.ts";

/** An app core with only the settings these tests change; each reply takes a turn. */
function core() {
  let settings = { verbosity: "terse", gpu: "default" } as unknown as Settings;
  const commands: string[] = [];
  const reply = async <T>(value: T): Promise<T> => {
    await new Promise((resolve) => setTimeout(resolve, 1));
    return value;
  };
  const client = {
    call(request: { command: string; args?: { settings: Settings } }) {
      commands.push(request.command);
      if (request.command === "refused") {
        return Promise.reject(new Error("refused"));
      }
      if (request.args !== undefined) settings = request.args.settings;
      return reply({ reply: "settings", ...settings });
    },
  } as unknown as Client;
  return { client, commands, saved: () => settings };
}

test("saves started together each keep the other's setting", async () => {
  const { client, commands, saved } = core();
  const [first, second] = await Promise.all([
    changeSettings(client, (s) => ({ ...s, verbosity: "verbose" })),
    changeSettings(client, (s) => ({ ...s, gpu: "highPerformance" })),
  ]);
  assert.deepEqual(saved(), { verbosity: "verbose", gpu: "highPerformance" });
  assert.deepEqual(first, { verbosity: "verbose", gpu: "default" });
  assert.deepEqual(second, saved());
  assert.deepEqual(commands, [
    "settings_get",
    "settings_set",
    "settings_get",
    "settings_set",
  ]);
});

test("a refused change does not stop the ones after it", async () => {
  const { client, saved } = core();
  const refused = inTurn(client, () =>
    client.call({ command: "refused" } as never),
  );
  const after = changeSettings(client, (s) => ({ ...s, verbosity: "verbose" }));
  await assert.rejects(refused, /refused/);
  await after;
  assert.equal(saved().verbosity, "verbose");
});

test("only changeSettings writes the settings", () => {
  const src = new URL("../src/", import.meta.url);
  const writers = readdirSync(src, { recursive: true, encoding: "utf8" })
    .map((file) => file.replaceAll("\\", "/"))
    .filter((file) => /\.tsx?$/.test(file) && !file.startsWith("e2e/"))
    .filter((file) =>
      readFileSync(new URL(file, src), "utf8").includes('"settings_set"'),
    );
  assert.deepEqual(writers, ["preferences/settings.ts"]);
});
