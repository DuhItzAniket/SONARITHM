// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

/** Hands a text with its ticket to the app core; whether it was queued there. */
export type SendText = (text: string, ticket: number) => Promise<boolean>;

/**
 * The UI's texts on their way through the app core's queue (ADR-0017 "Announcements from the
 * UI"). A text handed over is said when it comes back as an event, and nowhere else. Only
 * when the app core does not take it is it said here, and a later event for it is ignored.
 * There is no time limit: a late event would then say it twice.
 */
export interface TextQueue {
  /** The way to the app core, once its events arrive; `null` when there is none. */
  connect(send: SendText | null): void;
  /** Hands `text` over; `here` says it when the app core does not take it. */
  say(text: string, here: () => void): void;
  /** Whether the text with this ticket was said here, so its event is not said. */
  saidHere(ticket: number): boolean;
}

/** A queue without a way to the app core yet: until it has one, every text is said here. */
export function createTextQueue(): TextQueue {
  let send: SendText | null = null;
  let last = 0;
  /** One at a time, so that the app core gets the texts in their order. */
  let turn: Promise<void> = Promise.resolve();
  const here = new Set<number>();
  return {
    connect(way) {
      send = way;
    },
    say(text, sayHere) {
      const way = send;
      if (way === null) {
        sayHere();
        return;
      }
      last += 1;
      const ticket = last;
      turn = turn
        .then(() => way(text, ticket))
        .catch(() => false)
        .then((queued) => {
          if (queued) return;
          here.add(ticket);
          sayHere();
        });
    },
    saidHere: (ticket) => here.has(ticket),
  };
}
