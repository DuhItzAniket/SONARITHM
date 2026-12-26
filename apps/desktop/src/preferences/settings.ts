// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client, Settings } from "@sonarithm/ipc";

/** The settings in a `settings` reply, without its `reply` tag, ready for `settings_set`. */
export function settingsOf(
  reply: Settings & { readonly reply?: string },
): Settings {
  return Object.fromEntries(
    Object.entries(reply).filter(([key]) => key !== "reply"),
  ) as Settings;
}

/** What one part of the app changes: the settings with only its own values replaced. */
export type SettingsChange = (current: Settings) => Settings;

/** The last command that changes settings, for each app core. */
const last = new WeakMap<Client, Promise<unknown>>();

/**
 * Runs a command that changes the settings after the ones before it have finished, whether
 * or not they worked. `settings_set` replaces every setting, so a toggle or a device chosen
 * between its read and its write would be undone. Every command of the UI that changes
 * settings goes through here (`modality_toggle`, `choices_reset`, `device_select`).
 */
export function inTurn<T>(client: Client, run: () => Promise<T>): Promise<T> {
  const turn = (last.get(client) ?? Promise.resolve()).then(run, run);
  last.set(client, turn);
  return turn;
}

/**
 * Saves `change` over the settings as they are now, never over a copy read earlier, so a
 * setting that changed meanwhile is kept (F-235). Resolves with what was saved.
 */
export function changeSettings(
  client: Client,
  change: SettingsChange,
): Promise<Settings> {
  return inTurn(client, async () => {
    const current = settingsOf(await client.call({ command: "settings_get" }));
    return settingsOf(
      await client.call({
        command: "settings_set",
        args: { settings: change(current) },
      }),
    );
  });
}
