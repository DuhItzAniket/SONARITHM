// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type {
  Client,
  EffectiveSetting,
  Profile,
  ProfileInfo,
} from "@sonarithm/ipc";
import { IpcFailure } from "@sonarithm/ipc";
import { useCallback, useEffect, useRef, useState } from "react";

import { inTurn } from "../preferences/settings.ts";
import { PROJECT_ID, sameSound, speaks } from "./model.ts";

/** The profiles as the app core has them, with what each one holds. */
export interface Profiles {
  /** The presets, then the listener's own; not the project's. */
  readonly list: readonly ProfileInfo[];
  readonly contents: ReadonlyMap<string, Profile>;
  /** The profile in use; `null` for none. */
  readonly active: ProfileInfo | null;
  readonly effective: readonly EffectiveSetting[];
}

/** What the rest of the app does after a change of the profile in use. */
export interface ProfileFollowers {
  readonly onEffective: (settings: readonly EffectiveSetting[]) => void;
  readonly onKeysChange: () => void;
  /** The profile makes another sound: the spec is to be compiled again. */
  readonly onSoundChange: () => void;
}

/** Reads the list, what each profile holds and the settings in effect. */
export async function readProfiles(client: Client): Promise<Profiles> {
  const { profiles } = await client.call({ command: "profile_list" });
  const list = profiles.filter(({ id }) => id !== PROJECT_ID);
  const contents = await Promise.all(
    list.map(async ({ id }) => {
      const { profile } = await client.call({
        command: "profile_get",
        args: { id },
      });
      return [id, profile] as const;
    }),
  );
  const { settings } = await client.call({ command: "settings_effective" });
  return {
    list,
    contents: new Map(contents),
    active: list.find(({ active }) => active) ?? null,
    effective: settings,
  };
}

function activeProfile(profiles: Profiles | null): Profile | null {
  const id = profiles?.active?.id;
  return id === undefined ? null : (profiles?.contents.get(id) ?? null);
}

/** Why a change was not made. */
export interface Refusal {
  /** The app core's own sentence. */
  readonly cause: string;
  /** Whether the app core has said it: it does for `SNR-APP-094`. */
  readonly said: boolean;
}

/** The message of a failed command: the app core's own sentence. */
function causeOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/**
 * The profiles while `isOpen` (B05-T10). `change` runs commands, reads everything again,
 * says once what happened and lets the app follow. A refusal is returned, with nothing
 * changed.
 */
export function useProfiles(
  client: Client | null,
  isOpen: boolean,
  followers: ProfileFollowers,
): {
  readonly profiles: Profiles | null;
  /** Why the profiles could not be read. */
  readonly unread: string | null;
  readonly change: (
    run: (client: Client) => Promise<unknown>,
    say: (before: Profiles, after: Profiles) => void,
  ) => Promise<Refusal | null>;
} {
  const [profiles, setProfiles] = useState<Profiles | null>(null);
  const [unread, setUnread] = useState<string | null>(null);
  const follow = useRef(followers);
  useEffect(() => {
    follow.current = followers;
  });
  useEffect(() => {
    if (!isOpen || client === null) return;
    let live = true;
    readProfiles(client).then(
      (read) => {
        if (!live) return;
        setProfiles(read);
        setUnread(null);
      },
      (error: unknown) => {
        if (live) setUnread(causeOf(error));
      },
    );
    return () => {
      live = false;
    };
  }, [client, isOpen]);

  const change = useCallback(
    (
      run: (client: Client) => Promise<unknown>,
      say: (before: Profiles, after: Profiles) => void,
    ): Promise<Refusal | null> => {
      if (client === null) return Promise.resolve(null);
      // After the other changes of the settings, as the profile in use is one of them.
      return inTurn(client, async () => {
        const before = await readProfiles(client);
        await run(client);
        return { before, after: await readProfiles(client) };
      }).then(
        ({ before, after }) => {
          setProfiles(after);
          // The announcer is quiet while speech is off: it is told before a sentence that
          // ends with "Speech on.", and after one that ends with "Speech off.".
          const speech = speaks(after.effective);
          if (speech) follow.current.onEffective(after.effective);
          say(before, after);
          if (!speech) follow.current.onEffective(after.effective);
          follow.current.onKeysChange();
          if (!sameSound(activeProfile(before), activeProfile(after))) {
            follow.current.onSoundChange();
          }
          return null;
        },
        (error: unknown) => ({
          cause: causeOf(error),
          said: error instanceof IpcFailure && error.code === "SNR-APP-094",
        }),
      );
    },
    [client],
  );
  return { profiles, unread, change };
}
