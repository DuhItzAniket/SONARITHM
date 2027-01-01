// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";
import type {
  Client,
  SettingsNotice,
  SettingsNoticeInfo,
} from "@sonarithm/ipc";

import type { Announcement } from "../announcer/announcer.ts";
import { DEFAULT_KEYMAP } from "../commands/keymap.ts";

type Listener = (notice: SettingsNotice) => void;

/**
 * The notices about the settings from one app core (ADR-0017 "Settings notices"). It gives
 * each of them once, so nothing here may lose one: it listens from the start, asks once for
 * those that wait, and keeps what comes until something listens. It belongs to the
 * connection and not to a component, which React may mount twice.
 */
export class SettingsNotices {
  private readonly waiting: SettingsNotice[] = [];
  /** Events that came before the reply, which has the older ones; `null` after it. */
  private early: SettingsNotice[] | null = [];
  private listener: Listener | null = null;

  constructor(client: Client) {
    client.subscribe("app", (event) => {
      if (event.event !== "settings_notice") return;
      if (this.early === null) this.give([event.notice]);
      else this.early.push(event.notice);
    });
    const taken = (notices: readonly SettingsNoticeInfo[]) => {
      const early = this.early ?? [];
      this.early = null;
      this.give([...notices.map(({ notice }) => notice), ...early]);
    };
    client.call({ command: "settings_notices" }).then(
      (reply) => {
        taken(reply.notices);
      },
      () => {
        taken([]);
      },
    );
  }

  /** Gives `listener` what waits and what comes; returns a function that stops it. */
  listen(listener: Listener): () => void {
    this.listener = listener;
    this.give([]);
    return () => {
      if (this.listener === listener) this.listener = null;
    };
  }

  private give(notices: readonly SettingsNotice[]): void {
    this.waiting.push(...notices);
    if (this.listener === null) return;
    for (const notice of this.waiting.splice(0)) this.listener(notice);
  }
}

const sources = new WeakMap<Client, SettingsNotices>();

/** The one {@link SettingsNotices} of `client`. */
export function noticesOf(client: Client): SettingsNotices {
  let source = sources.get(client);
  if (source === undefined) {
    source = new SettingsNotices(client);
    sources.set(client, source);
  }
  return source;
}

/** The names of commands as the app shows them; an ID that has none stays as it is. */
function commandNames(t: Localizer, ids: readonly string[]): string {
  const names = ids.map((id) => {
    const spec = DEFAULT_KEYMAP.find((command) => command.id === id);
    return spec === undefined ? id : t.format(spec.name);
  });
  return new Intl.ListFormat(t.locale, { type: "conjunction" }).format(names);
}

/** The sentence for a notice, by its kind; the app core's own message is for logs. */
export function noticeText(t: Localizer, notice: SettingsNotice): string {
  switch (notice.kind) {
    case "restored":
    case "reset":
      return t.format(
        notice.kind === "restored"
          ? "ui-settings-restored"
          : "ui-settings-reset",
        {
          // Without the copy's name there is nothing to find it by.
          kept: notice.kept && notice.keptAs !== null ? "yes" : "no",
          name: notice.keptAs ?? "",
        },
      );
    case "newer":
      return t.format("ui-settings-newer");
    case "unreadable":
      return t.format("ui-settings-unreadable");
    case "keys_refused":
      return t.format("ui-settings-keys-refused", {
        count: { number: notice.commands.length },
        commands: commandNames(t, notice.commands),
      });
    case "project_keys":
      return t.format("ui-settings-project-keys");
    case "speech_kept":
      return t.format("ui-settings-speech-kept", {
        project: notice.project ? "yes" : "no",
      });
    case "not_saved":
      return t.format("ui-settings-not-saved");
  }
}

/**
 * Whether a notice is about the user's own settings: something was lost, or will be. It is
 * then an error, spoken with speech off too, and stays on the page until it is dismissed. A
 * project's keys that are not used are neither: nothing of the user's has changed. Nor is a
 * project that turns every output off: speech is on, so that is heard.
 */
export function aboutOwnSettings(notice: SettingsNotice): boolean {
  if (notice.kind === "speech_kept") return !notice.project;
  return notice.kind !== "project_keys";
}

/** What is said of a notice, once. Polite, so that several at the start are all heard. */
export function noticeSpeech(
  t: Localizer,
  notice: SettingsNotice,
): Announcement {
  return {
    text: noticeText(t, notice),
    assertive: false,
    ...(aboutOwnSettings(notice) ? { error: true } : {}),
  };
}
