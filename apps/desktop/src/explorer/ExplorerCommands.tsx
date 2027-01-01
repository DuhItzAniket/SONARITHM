// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type {
  Client,
  EffectiveSetting,
  NavResult,
  NavVerb,
  ToggleTarget,
} from "@sonarithm/ipc";
import { useState } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useCommand, useCommandTable } from "../commands/context.tsx";
import { useLocalizer } from "../i18n.ts";
import { changeSettings, inTurn } from "../preferences/settings.ts";
import type { XKind } from "../plot/calendar.ts";
import type { ValueKind } from "./ValueDialog.tsx";
import { ValueDialog } from "./ValueDialog.tsx";

/** The explorer's movement commands and the AUDAXIS verb each sends (keyboard §4.2). */
const MOVES: readonly (readonly [string, NavVerb])[] = [
  ["nav.next", { verb: "next" }],
  ["nav.previous", { verb: "previous" }],
  ["nav.jumpForward", { verb: "jumpForward" }],
  ["nav.jumpBack", { verb: "jumpBack" }],
  ["nav.first", { verb: "first" }],
  ["nav.last", { verb: "last" }],
  ["nav.into", { verb: "into" }],
  ["nav.activate", { verb: "activate" }],
  ["nav.out", { verb: "out" }],
  ["nav.nextSeries", { verb: "nextSeries" }],
  ["nav.previousSeries", { verb: "previousSeries" }],
  ["nav.maximum", { verb: "maximum" }],
  ["nav.minimum", { verb: "minimum" }],
  ["nav.nextInsight", { verb: "nextInsight" }],
  ["nav.previousInsight", { verb: "previousInsight" }],
  ["nav.xAxis", { verb: "landmark", landmark: "xAxis" }],
  ["nav.yAxis", { verb: "landmark", landmark: "yAxis" }],
  ["nav.insights", { verb: "landmark", landmark: "insights" }],
  ["nav.filters", { verb: "landmark", landmark: "filters" }],
  ["nav.dataset", { verb: "landmark", landmark: "dataset" }],
];

/** The toggles (keyboard §5.5) and what each flips in the app core. */
const TOGGLES: readonly (readonly [string, ToggleTarget])[] = [
  ["mod.speech", "speech"],
  ["mod.sonification", "sonification"],
  ["mod.braille", "braille"],
  ["mod.visual", "visual"],
  ["mod.verbosity", "verbosity"],
];

/**
 * The chart explorer's commands (B03-T09; keyboard-and-navigation §4.2, §5.4), registered
 * for the whole app rather than with the Plot tab, so the palette lists and runs them from
 * anywhere (KB-01); their keys still work only while the explorer has the focus (KB-02).
 * Each sends a verb that moves Rust's one cursor (`nav_move`, ADR-0017 "Navigation"); the
 * table, the plot and the readout follow it. G and Primary+F ask for a value first; the
 * dialog returns the focus to wherever it was opened from.
 *
 * The toggles (T, S, B, V, Shift+T) flip the effective value in the app core
 * (`modality_toggle`), which saves the choice over the profile, acts on it and announces
 * it; `onEffective` gets the effective settings it replies with. A refusal (the last
 * non-visual output, SNR-APP-094) is announced by the app core.
 *
 * Q (`query.menu`, keyboard §7) asks the app to open the explorer's query menu, which
 * lives with the explorer in the Plot tab (`onQueryMenu`).
 *
 * A key that the app core refuses because nothing is compiled is answered (`onRefused`),
 * never met with silence. "Find a value" asks for its value first, so it is refused before
 * that (`refusal`). It searches the data the explorer's keys move through; when another is
 * shown, the dialog names it (`searches`).
 *
 * Shift+B (`mod.brailleMode`, keyboard §5.5, B03-T10) switches the braille line between
 * the review line and the sparkline. That is a device setting, not a modality, so it is
 * saved in the settings (`settings.braille.mode`, ADR-0017 "Braille"), never a profile or
 * the toggles' layer, and the change is said here.
 */
export function ExplorerCommands({
  client,
  announcer,
  onEffective,
  onQueryMenu,
  onFlip,
  onRefused,
  onMoved,
  onWhere,
  refusal,
  searches,
  x,
}: {
  readonly client: Client | null;
  readonly announcer: Announcer;
  readonly onEffective: (settings: readonly EffectiveSetting[]) => void;
  readonly onQueryMenu: () => void;
  /** Flips the polarity of the current series in the listener's profile (P; SDR-15). */
  readonly onFlip: () => void;
  /** What the chart's x values are, for typing one. */
  readonly x: XKind;
  /** The app core refused to move or to say where the cursor is. */
  readonly onRefused: (error: unknown) => void;
  /** The app core has answered a verb, also one that kept the cursor. */
  readonly onMoved: (result: NavResult) => void;
  /** The app core has said where the cursor is. */
  readonly onWhere: () => void;
  /** Why there is nothing to find a value in, in words; `null` when there is. */
  readonly refusal: string | null;
  /** The name of the data the keys explore, when another one is shown. */
  readonly searches: string | null;
}) {
  const t = useLocalizer();
  const [dialog, setDialog] = useState<ValueKind | null>(null);
  const move = (verb: NavVerb) => {
    void client
      ?.call({ command: "nav_move", args: { verb } })
      .then(onMoved, onRefused);
  };
  useCommandTable(
    MOVES.map(([id, verb]) => [
      id,
      () => {
        move(verb);
      },
    ]),
  );
  useCommand("nav.goTo", () => {
    setDialog("goTo");
  });
  useCommand("nav.findValue", () => {
    if (refusal === null) {
      setDialog("find");
      return;
    }
    announcer.announce({
      text: refusal,
      assertive: false,
      error: true,
      passing: true,
    });
  });
  useCommand("query.menu", onQueryMenu);
  useCommand("map.flipPolarity", onFlip);
  useCommand("nav.whereAmI", () => {
    void client?.call({ command: "nav_where" }).then(onWhere, onRefused);
  });
  useCommand("nav.repeat", () => {
    void client?.call({ command: "announce_repeat" }).catch(() => undefined);
  });
  useCommandTable(
    TOGGLES.map(([id, modality]) => [
      id,
      () => {
        if (client === null) return;
        void inTurn(client, () =>
          client.call({ command: "modality_toggle", args: { modality } }),
        )
          .then((reply) => {
            onEffective(reply.settings);
          })
          .catch(() => undefined);
      },
    ]),
  );
  useCommand("mod.brailleMode", () => {
    if (client === null) return;
    void changeSettings(client, (current) => ({
      ...current,
      braille: {
        ...current.braille,
        mode: current.braille.mode === "sparkline" ? "review" : "sparkline",
      },
    }))
      .then(({ braille: { mode } }) => {
        announcer.announce({
          text: t.format("ui-braille-mode-changed", { mode }),
          assertive: false,
        });
      })
      .catch(() => undefined);
  });
  useCommand("mod.reset", () => {
    if (client === null) return;
    void inTurn(client, () => client.call({ command: "choices_reset" }))
      .then((reply) => {
        onEffective(reply.settings);
      })
      .catch(() => undefined);
  });
  return (
    <ValueDialog
      kind={dialog}
      x={x}
      searches={searches}
      onClose={() => {
        setDialog(null);
      }}
      onGo={(kind, value) => {
        move(
          kind === "goTo"
            ? { verb: "goTo", x: { number: value } }
            : { verb: "findValue", value },
        );
      }}
    />
  );
}
