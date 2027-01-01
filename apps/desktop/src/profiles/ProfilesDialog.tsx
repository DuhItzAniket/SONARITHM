// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client, DiagnosticInfo, Profile } from "@sonarithm/ipc";
import {
  Button,
  DialogActions,
  ModalDialog,
  Option,
  Select,
} from "@sonarithm/ui";
import { useEffect, useId, useRef, useState } from "react";

import type { RoutedAnnouncer } from "../announcer/announcer.ts";
import { useLocalizer } from "../i18n.ts";
import {
  emptyProfile,
  isPreset,
  linesOf,
  speaks,
  turnsSpeechOff,
} from "./model.ts";
import { ProfileFiles } from "./ProfileFiles.tsx";
import { ProfileSettings } from "./ProfileSettings.tsx";
import styles from "./profiles.module.css";
import type { ProfileFollowers, Profiles, Refusal } from "./useProfiles.ts";
import { useProfiles } from "./useProfiles.ts";

/** The option for no profile: an empty key would stand for no choice in React Aria. */
const NONE = "none";

/** How speech changes with a profile, for the sentence that says the profile is in use. */
function speechAfter(before: Profiles, after: Profiles): "on" | "off" | "same" {
  const now = speaks(after.effective);
  return now === speaks(before.effective) ? "same" : now ? "on" : "off";
}

/**
 * The listener's own preferences (B05-T10; ADR-0020, SDR-38, A11Y-12): a preset or a
 * profile of one's own to choose, in words what it sets and what holds instead, and the
 * settings of one's own. A choice counts on Enter, not while the arrows move, since it
 * changes the sound and can turn speech off, which the option says before that. The app
 * core refuses a profile that would leave speech, sound and braille all off
 * (`SNR-APP-094`) and says so itself.
 */
export function ProfilesDialog({
  client,
  announcer,
  isOpen,
  onOpenChange,
  instruments,
  ...followers
}: {
  readonly client: Client | null;
  readonly announcer: RoutedAnnouncer;
  readonly isOpen: boolean;
  readonly onOpenChange: (isOpen: boolean) => void;
  /** The names of the library's instruments, as the app core lists them (SDR-29). */
  readonly instruments: readonly string[];
} & ProfileFollowers) {
  const t = useLocalizer();
  const setsHeading = useId();
  const { profiles, unread, change } = useProfiles(client, isOpen, followers);
  const [refusal, setRefusal] = useState<string | null>(null);
  const active = profiles?.active ?? null;
  const profile: Profile | null =
    active === null ? null : (profiles?.contents.get(active.id) ?? null);
  // The select waits for the profiles, so it takes the focus then, unless the listener has
  // moved on (F-236).
  const body = useRef<HTMLDivElement>(null);
  const ready = isOpen && profiles !== null;
  useEffect(() => {
    if (!ready) return;
    const dialog = body.current?.closest('[role="dialog"]');
    if (dialog !== undefined && dialog === document.activeElement) {
      body.current?.querySelector("button")?.focus();
    }
  }, [ready]);
  const say = (text: string) => {
    announcer.announce({ text, assertive: false });
  };
  /** Shows why nothing was changed, and says it if the app core has not. */
  const refused = ({ cause, said }: Refusal) => {
    const text = said ? cause : t.format("ui-profile-failed", { cause });
    setRefusal(text);
    if (!said) announcer.announce({ text, assertive: false, error: true });
  };
  /** Runs a change and shows its refusal; whether it was made. */
  const make = async (...args: Parameters<typeof change>): Promise<boolean> => {
    const refusal = await change(...args);
    if (refusal === null) setRefusal(null);
    else refused(refusal);
    return refusal === null;
  };

  const use = (id: string | null) => {
    if (id === (active?.id ?? null)) return;
    void make(
      (own) => own.call({ command: "profile_activate", args: { id } }),
      (before, after) => {
        const speech = speechAfter(before, after);
        say(
          after.active === null
            ? t.format("ui-profile-out-of-use", { speech })
            : t.format("ui-profile-in-use", {
                name: after.active.name,
                speech,
              }),
        );
      },
    );
  };

  /** Saves `next` as a new profile and uses it. */
  const saveNew = (next: Profile) =>
    make(
      async (own) => {
        const known = new Set(profiles?.list.map(({ id }) => id));
        const saved = await own.call({
          command: "profile_save",
          args: { id: null, profile: next },
        });
        const made = saved.profiles.find(({ id }) => !known.has(id));
        if (made !== undefined) {
          await own.call({
            command: "profile_activate",
            args: { id: made.id },
          });
        }
      },
      () => {
        say(t.format("ui-profile-copied", { name: next.name }));
      },
    );

  const importFrom = (path: string) => {
    let warnings: readonly DiagnosticInfo[] = [];
    void make(
      async (own) => {
        ({ warnings } = await own.call({
          command: "profile_import",
          args: { path },
        }));
      },
      (before, after) => {
        const known = new Set(before.list.map(({ id }) => id));
        const made = after.list.find(({ id }) => !known.has(id));
        // What was left out of a newer file is said with it.
        say(
          [
            t.format("ui-profile-imported", { name: made?.name ?? "" }),
            ...warnings.map(({ message }) => message),
          ].join(" "),
        );
      },
    );
  };
  const exportTo = (path: string) => {
    if (active === null) return;
    const { id, name } = active;
    void make(
      (own) => own.call({ command: "profile_export", args: { id, path } }),
      () => {
        const file = path.split(/[\\/]/).at(-1) ?? "";
        say(t.format("ui-profile-exported", { name, file }));
      },
    );
  };

  const lines =
    profile === null || profiles === null
      ? []
      : linesOf(t, profile, profiles.effective);

  return (
    <ModalDialog
      title={t.format("ui-profiles")}
      isOpen={isOpen}
      onOpenChange={(open) => {
        if (!open) setRefusal(null);
        onOpenChange(open);
      }}
    >
      {(close) => (
        <div ref={body} className={styles.body}>
          {unread !== null && (
            <p role="alert" className={styles.refusal}>
              {t.format("ui-profile-unread", { cause: unread })}
            </p>
          )}
          <Select
            label={t.format("ui-profile")}
            description={t.format(
              profile === null
                ? "ui-profile-none-note"
                : turnsSpeechOff(profile)
                  ? "ui-profile-speech-off-note"
                  : "ui-profile-presets-note",
            )}
            value={active?.id ?? NONE}
            isDisabled={profiles === null}
            onChange={(key) => {
              if (key !== null) use(key === NONE ? null : String(key));
            }}
          >
            <Option id={NONE}>{t.format("ui-profile-none")}</Option>
            {(profiles?.list ?? []).map(({ id, name }) => {
              const held = profiles?.contents.get(id);
              return (
                <Option
                  key={id}
                  id={id}
                  {...(held !== undefined && turnsSpeechOff(held)
                    ? { description: t.format("ui-profile-speech-off-hint") }
                    : {})}
                >
                  {isPreset(id)
                    ? t.format("ui-profile-preset", { name })
                    : name}
                </Option>
              );
            })}
          </Select>
          {refusal !== null && (
            // Not an alert: the app core says it, or the field that was refused does.
            <p className={styles.refusal}>{refusal}</p>
          )}
          {profile !== null && (
            <section aria-labelledby={setsHeading} className={styles.section}>
              <h3 id={setsHeading} className={styles.heading}>
                {t.format("ui-profile-sets")}
              </h3>
              {lines.length === 0 ? (
                <p className={styles.note}>
                  {t.format("ui-profile-sets-nothing")}
                </p>
              ) : (
                <ul className={styles.lines}>
                  {lines.map(({ key, text }) => (
                    <li key={key}>{text}</li>
                  ))}
                </ul>
              )}
              {lines.some(({ byYou }) => byYou) && (
                <div className={styles.row}>
                  <Button
                    onPress={() => {
                      // The app core announces the reset, or why it is refused.
                      void make(
                        (own) => own.call({ command: "choices_reset" }),
                        () => undefined,
                      );
                    }}
                  >
                    {t.format("ui-profile-use-its-choices")}
                  </Button>
                </div>
              )}
            </section>
          )}
          {(active === null || isPreset(active.id)) && profiles !== null && (
            <div className={styles.row}>
              <Button
                onPress={() => {
                  void saveNew(
                    profile === null
                      ? emptyProfile(t.format("ui-profile-first-name"))
                      : {
                          ...profile,
                          name: t.format("ui-profile-copy-name", {
                            name: profile.name,
                          }),
                        },
                  );
                }}
              >
                {t.format("ui-profile-copy")}
              </Button>
            </div>
          )}
          {active !== null && !isPreset(active.id) && profile !== null && (
            <ProfileSettings
              key={active.id}
              profile={profile}
              instruments={instruments}
              onSay={say}
              onSave={(next, said) =>
                make(
                  (own) =>
                    own.call({
                      command: "profile_save",
                      args: { id: active.id, profile: next },
                    }),
                  () => {
                    say(said);
                  },
                )
              }
            />
          )}
          <ProfileFiles
            exports={active?.name ?? null}
            isDisabled={profiles === null}
            onImport={importFrom}
            onExport={exportTo}
            onFailed={(cause) => {
              refused({ cause, said: false });
            }}
          />
          <DialogActions>
            <Button onPress={close}>{t.format("ui-close-window")}</Button>
          </DialogActions>
        </div>
      )}
    </ModalDialog>
  );
}
