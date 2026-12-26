// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { MenuButton, MenuItem, MenuSection } from "@sonarithm/ui";
import { useEffect, useRef } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useCommand } from "../commands/context.tsx";
import { useLocalizer } from "../i18n.ts";
import { SPEEDS, speedStep } from "./speed.ts";
import type { TransportView } from "./useTransport.ts";

/**
 * The playback speed (FR-050; keyboard §5.3): a menu button that shows the speed the app core
 * reports, and the commands Faster, Slower and Normal speed. Each change is said once, from
 * the reply. A live stream comes as fast as it comes, so while one is heard the button says
 * why it is unavailable (`whyId` is that text's ID), and so does pressing it or a command.
 */
export function SpeedMenu({
  transport,
  announcer,
  whyId,
}: {
  readonly transport: TransportView;
  readonly announcer?: Announcer;
  readonly whyId: string;
}) {
  const t = useLocalizer();
  const { state, intend, sped, askedSpeed } = transport;
  const speed = state?.speed ?? 1;
  const live = state?.live === true;
  const say = (text: string, error = false) => {
    announcer?.announce({
      text,
      assertive: false,
      // Each step replaces the last in the history, as seeks do (keyboard §9.1).
      ...(error ? { error } : { live: "transport-speed" }),
    });
  };
  const refuse = () => {
    // The answer to a press that did nothing, so it is said with speech off too.
    say(t.format("ui-speed-live"), true);
  };
  const set = (next: number) => {
    if (live) refuse();
    else intend({ kind: "speed", speed: next });
  };
  const step = (direction: 1 | -1) => {
    if (live) {
      refuse();
      return;
    }
    const from = askedSpeed ?? speed;
    const next = speedStep(from, direction);
    if (next === null) {
      say(
        t.format(direction === 1 ? "ui-speed-fastest" : "ui-speed-slowest", {
          speed: { number: from },
        }),
      );
    } else {
      set(next);
    }
  };
  useCommand("transport.faster", () => {
    step(1);
  });
  useCommand("transport.slower", () => {
    step(-1);
  });
  useCommand("transport.normalSpeed", () => {
    set(1);
  });

  const said = useRef(sped?.seq ?? 0);
  useEffect(() => {
    if (sped === null || sped.seq === said.current) return;
    said.current = sped.seq;
    announcer?.announce(
      sped.speed === null
        ? {
            text: t.format(live ? "ui-speed-live" : "ui-speed-failed"),
            assertive: false,
            error: true,
          }
        : {
            text: t.format("ui-speed-is", { speed: { number: sped.speed } }),
            assertive: false,
            live: "transport-speed",
          },
    );
  }, [sped, live, announcer, t]);

  // A speed set by something else (an agent, a later version) is shown and chosen too.
  const offered = SPEEDS.some((s) => s === speed)
    ? SPEEDS
    : [...SPEEDS, speed].sort((a, b) => a - b);
  return (
    <MenuButton
      label={t.format("ui-speed", { speed: { number: speed } })}
      variant="quiet"
      selectionMode="single"
      disallowEmptySelection
      selectedKeys={[String(speed)]}
      onAction={(key) => {
        set(Number(key));
      }}
      unavailable={live ? { describedBy: whyId, onPress: refuse } : null}
    >
      <MenuSection title={t.format("ui-speed-pitch")}>
        {offered.map((s) => (
          <MenuItem key={s} id={String(s)}>
            {t.format("ui-speed-option", { speed: { number: s } })}
          </MenuItem>
        ))}
      </MenuSection>
    </MenuButton>
  );
}
