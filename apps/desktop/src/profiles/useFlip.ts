// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client, EffectiveSetting } from "@sonarithm/ipc";
import { useCallback, useEffect, useState } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useLocalizer } from "../i18n.ts";
import { inTurn } from "../preferences/settings.ts";
import type { SpecStore } from "../spec/store.ts";
import type { InUse } from "./polarity.ts";
import { flipSpeech } from "./polarity.ts";

/** Reads the profile in use and the settings in effect. */
async function readInUse(client: Client): Promise<InUse> {
  const { profiles } = await client.call({ command: "profile_list" });
  const info = profiles.find(({ active }) => active) ?? null;
  const held =
    info === null
      ? null
      : await client.call({ command: "profile_get", args: { id: info.id } });
  const { settings } = await client.call({ command: "settings_effective" });
  return { info, profile: held?.profile ?? null, effective: settings };
}

/** The flip a profile keeps (SDR-15), as the Inspector and P use it. */
export interface Flip {
  readonly inUse: InUse | null;
  /** Flips `field`, or flips it back, and says what that did. */
  readonly flip: (field: string) => void;
}

/**
 * The flips of the profile in use, read again when the spec (`text`) or the settings in
 * effect (`stamp`) change. A flip compiles the spec, which would end live listening, so it
 * is refused then, in words.
 */
export function useFlip({
  client,
  store,
  announcer,
  text,
  stamp,
  listening,
  onEffective,
}: {
  readonly client: Client | null;
  readonly store: SpecStore | null;
  readonly announcer: Announcer;
  readonly text: string | null;
  /** Changes whenever the settings in effect may have. */
  readonly stamp: unknown;
  readonly listening: boolean;
  readonly onEffective: (settings: readonly EffectiveSetting[]) => void;
}): Flip {
  const t = useLocalizer();
  const [inUse, setInUse] = useState<InUse | null>(null);
  useEffect(() => {
    if (client === null || text === null) return;
    let live = true;
    readInUse(client).then(
      (read) => {
        if (live) setInUse(read);
      },
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, [client, text, stamp]);

  const flip = useCallback(
    (field: string) => {
      if (client === null || store === null) return;
      const refuse = (reason: string) => {
        announcer.announce({ text: reason, assertive: false, error: true });
      };
      if (listening) {
        refuse(t.format("ui-flip-live"));
        return;
      }
      inTurn(client, async () => {
        const before = await readInUse(client);
        await store.flipPolarity(field);
        return { before, after: await readInUse(client) };
      }).then(
        ({ before, after }) => {
          setInUse(after);
          announcer.announce({
            text: flipSpeech(t, field, before, after),
            assertive: false,
          });
          onEffective(after.effective);
        },
        (error: unknown) => {
          refuse(
            t.format("ui-profile-failed", {
              cause: error instanceof Error ? error.message : String(error),
            }),
          );
        },
      );
    },
    [client, store, announcer, t, listening, onEffective],
  );
  return { inUse, flip };
}
