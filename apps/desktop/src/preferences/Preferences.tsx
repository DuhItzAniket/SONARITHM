// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type {
  Client,
  DeviceSummary,
  EffectiveSetting,
  Settings,
} from "@sonarithm/ipc";
import {
  Button,
  DialogActions,
  ModalDialog,
  NumberField,
  Option,
  Select,
  Slider,
  Switch,
} from "@sonarithm/ui";
import { useEffect, useRef, useState } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { displayChord } from "../commands/chords.ts";
import { useCommands } from "../commands/context.tsx";
import { useLocalizer } from "../i18n.ts";
import { KeyboardPreferences } from "./KeyboardPreferences.tsx";
import styles from "./preferences.module.css";
import type { SettingsChange } from "./settings.ts";
import { changeSettings, inTurn, settingsOf } from "./settings.ts";

/** The key of the "System default" device option. */
const SYSTEM_DEFAULT = "system-default";

/** The sonification volume range in dB (settings.rs: −60 to 0 dB, A11Y-15). */
const VOLUME = { min: -60, max: 0 } as const;

/** The names of the values of the `theme` setting (design-language §5.4), in their order. */
const THEME_NAMES = {
  system: "ui-theme-system",
  light: "ui-theme-light",
  dark: "ui-theme-dark",
  highContrastLight: "ui-theme-high-contrast-light",
  highContrastDark: "ui-theme-high-contrast-dark",
} as const satisfies Record<Settings["theme"], string>;
const THEMES = Object.keys(THEME_NAMES) as (keyof typeof THEME_NAMES)[];

/** The calibrated latency range in milliseconds (settings.rs `LATENCY_RANGE_S`: 0 to 1 s). */
const LATENCY_MS = { min: 0, max: 1000 } as const;

/**
 * Only WebView2 (Windows) can be asked for the discrete GPU (F-044); the host passes the
 * switch at start-up. WebView2's user agent names Windows.
 */
const GPU_CHOOSABLE = navigator.userAgent.includes("Windows");

/**
 * Preferences (B01-T08), opened by `app.preferences` (Ctrl+Comma, Cmd+Comma). The Audio
 * section picks the output device (`devices_list`, `device_select`) and sets the
 * sonification volume, which is SONARITHM's own level and never the system volume (A11Y-15).
 * Rust owns both values (09 §3): the dialog shows what the app core reports, and saves only
 * the setting the person changed ({@link changeSettings}).
 *
 * An output that cannot be used, such as one unplugged since the dialog opened, is refused
 * in words beside the select and by the announcer, and the old choice stays (F-304).
 */
export function Preferences({
  client,
  announcer,
  isOpen,
  onOpenChange,
  onKeysChange,
  onSaved,
  onVolumeChange,
  braille = false,
  onEffective,
  onProfiles,
  profilesOpen = false,
}: {
  readonly client: Client | null;
  readonly announcer: Announcer;
  readonly isOpen: boolean;
  readonly onOpenChange: (isOpen: boolean) => void;
  /** Called after the keyboard section saved, so the app applies the new keys. */
  readonly onKeysChange?: () => void;
  /** Called with the settings after each save, for views that follow a setting. */
  readonly onSaved?: (settings: Settings) => void;
  /** Called after the sonification volume was saved with another value. */
  readonly onVolumeChange?: () => void;
  /** Whether braille output is on (the effective modality, as B sets it). */
  readonly braille?: boolean;
  /** Gets the effective settings after the braille switch changed them. */
  readonly onEffective?: (settings: readonly EffectiveSetting[]) => void;
  /** Opens the profiles, which have a dialog of their own (B05-T10). */
  readonly onProfiles?: () => void;
  /** Whether that dialog is open over this one; the profile in use is read after it. */
  readonly profilesOpen?: boolean;
}) {
  const t = useLocalizer();
  const registry = useCommands();
  const completeKey = registry.bindings("spec.complete")[0];
  const [settings, setSettings] = useState<Settings | null>(null);
  const [devices, setDevices] = useState<readonly DeviceSummary[]>([]);
  const [volume, setVolume] = useState<number | null>(null);

  useEffect(() => {
    if (!isOpen || client === null) {
      return;
    }
    let live = true;
    Promise.all([
      client.call({ command: "settings_get" }),
      client.call({ command: "devices_list" }),
    ]).then(
      ([current, list]) => {
        if (live) {
          setSettings(settingsOf(current));
          setVolume(current.audio.volumeDb);
          setDevices(list.devices);
        }
      },
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, [isOpen, client]);

  /** The name of the profile in use; `null` for none, or before it is read. */
  const [profile, setProfile] = useState<string | null>(null);
  useEffect(() => {
    if (!isOpen || profilesOpen || client === null) return;
    let live = true;
    client.call({ command: "profile_list" }).then(
      ({ profiles }) => {
        if (live) {
          setProfile(profiles.find(({ active }) => active)?.name ?? null);
        }
      },
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, [isOpen, profilesOpen, client]);

  // The first control is disabled until the settings are read, so it cannot take the focus
  // when the dialog opens: it takes it then, unless the user has moved on (F-236).
  const first = useRef<HTMLElement>(null);
  const ready = isOpen && settings !== null;
  useEffect(() => {
    if (!ready) return;
    const dialog = first.current?.closest('[role="dialog"]');
    if (dialog !== undefined && dialog === document.activeElement) {
      first.current?.querySelector("button")?.focus();
    }
  }, [ready]);

  /** Why the output chosen last was refused, until another is chosen or the dialog closes. */
  const [refusal, setRefusal] = useState<string | null>(null);
  // The announcer says it, and some screen readers also read a focused control's description
  // again when it changes, so it describes the select only once the focus has left it (08 §4,
  // F-294).
  const onDevice = useRef(false);
  const [spoken, setSpoken] = useState(false);
  /** The output choice whose answer the dialog waits for; none once it has closed. */
  const choosing = useRef<symbol | null>(null);

  /** The words for the refusal of `id`, from the outputs and the choice there are now. */
  const refusalOf = (
    id: string | null,
    kept: string | null,
    list: readonly DeviceSummary[] | null,
  ): string => {
    const nameOf = (wanted: string | null) =>
      wanted === null
        ? t.format("ui-system-default-device")
        : [...(list ?? []), ...devices].find((d) => d.id === wanted)?.name;
    const name = nameOf(id) ?? "";
    // The app core's own message holds the device's ID, which means nothing to a person.
    if (id === null || list === null || list.some((d) => d.id === id)) {
      return t.format("ui-output-device-failed", { name });
    }
    const current = nameOf(kept);
    return current === undefined || kept === id
      ? t.format("ui-output-device-gone", { name })
      : t.format("ui-output-device-gone-kept", { name, device: current });
  };

  const chooseDevice = async (client: Client, id: string | null) => {
    const mine = Symbol("output");
    choosing.current = mine;
    const latest = () => choosing.current;
    setRefusal(null);
    const worked = await inTurn(client, () =>
      client.call({ command: "device_select", args: { id } }),
    ).then(
      () => true,
      () => false,
    );
    // What is true now, whatever the answer was: the choice, and after a refusal also the
    // outputs, so one that is gone leaves the list.
    const [current, list] = await Promise.all([
      client.call({ command: "settings_get" }).then(settingsOf, () => null),
      worked
        ? null
        : client.call({ command: "devices_list" }).then(
            (reply) => reply.devices,
            () => null,
          ),
    ]);
    if (current !== null) setSettings(current);
    if (list !== null) setDevices(list);
    // Another output was chosen meanwhile: its answer is the one that counts.
    const replaced = latest() !== null && latest() !== mine;
    if (worked || replaced) return;
    const kept = (current ?? settings)?.audio.device ?? null;
    const text = refusalOf(id, kept, list);
    if (latest() === mine) {
      setSpoken(onDevice.current);
      setRefusal(text);
    }
    announcer.announce({ text, assertive: false, error: true });
  };

  /** Saves one change over the current settings, then shows what was saved. */
  const save = (change: SettingsChange, then?: (saved: Settings) => void) => {
    if (client === null) {
      return;
    }
    changeSettings(client, change).then(
      (saved) => {
        setSettings(saved);
        then?.(saved);
      },
      () => undefined,
    );
  };

  const saveVolume = (volumeDb: number) => {
    const before = settings?.audio.volumeDb;
    save(
      (current) => ({ ...current, audio: { ...current.audio, volumeDb } }),
      (saved) => {
        setVolume(saved.audio.volumeDb);
        if (saved.audio.volumeDb !== before) onVolumeChange?.();
      },
    );
  };

  // The device the latency belongs to: the chosen one, or the system default's ID.
  const latencyDevice =
    settings?.audio.device ??
    devices.find((device) => device.isDefault)?.id ??
    null;
  const storedLatencyS =
    latencyDevice === null
      ? undefined
      : settings?.audio.calibratedLatencyS[latencyDevice];

  /**
   * Stores the measured latency of the current device (ADR-0016; B04-T04), or removes it
   * when the field is emptied, so the playhead goes back to the system's estimate. The
   * device ID stays in the local settings file only (rule 9).
   */
  const saveLatency = (milliseconds: number) => {
    if (latencyDevice === null) {
      return;
    }
    save((current) => {
      const latencies = { ...current.audio.calibratedLatencyS };
      if (Number.isNaN(milliseconds)) {
        Reflect.deleteProperty(latencies, latencyDevice);
      } else {
        latencies[latencyDevice] = milliseconds / 1000;
      }
      return {
        ...current,
        audio: { ...current.audio, calibratedLatencyS: latencies },
      };
    });
  };

  /** Shows the chosen theme at once (`onSaved`), and keeps it. */
  const saveTheme = (theme: Settings["theme"]) => {
    save((current) => ({ ...current, theme }), onSaved);
  };

  const saveGpu = (highPerformance: boolean) => {
    save((current) => ({
      ...current,
      gpu: highPerformance ? "highPerformance" : "default",
    }));
  };

  /**
   * Whether the spec editor's completion list opens while typing (B05-T03). Off by default:
   * a list that opens while typing interrupts speech (INFER, OD-30).
   */
  const saveAutoComplete = (autoComplete: boolean) => {
    save(
      (current) => ({
        ...current,
        editor: { ...current.editor, autoComplete },
      }),
      onSaved,
    );
  };

  return (
    <ModalDialog
      title={t.format("ui-preferences")}
      isOpen={isOpen}
      onOpenChange={(open) => {
        if (!open) {
          choosing.current = null;
          setRefusal(null);
          // A control that goes away with the dialog is not told that it loses the focus.
          onDevice.current = false;
        }
        onOpenChange(open);
      }}
    >
      {(close) => (
        <>
          <section
            ref={first}
            aria-labelledby="preferences-audio"
            className={styles.section}
          >
            <h3 id="preferences-audio" className={styles.heading}>
              {t.format("ui-audio")}
            </h3>
            <Select
              label={t.format("ui-output-device")}
              value={settings?.audio.device ?? SYSTEM_DEFAULT}
              onChange={(key) => {
                if (key === null || client === null) return;
                void chooseDevice(
                  client,
                  key === SYSTEM_DEFAULT ? null : String(key),
                );
              }}
              onFocus={() => {
                onDevice.current = true;
              }}
              onBlur={() => {
                onDevice.current = false;
                setSpoken(false);
              }}
              isDisabled={settings === null}
              {...(refusal !== null && !spoken
                ? { "aria-describedby": "preferences-output-refusal" }
                : {})}
            >
              <Option id={SYSTEM_DEFAULT}>
                {t.format("ui-system-default-device")}
              </Option>
              {devices.map((device) => (
                <Option key={device.id} id={device.id}>
                  {device.name}
                </Option>
              ))}
            </Select>
            {refusal !== null && (
              <p id="preferences-output-refusal" className={styles.refusal}>
                {refusal}
              </p>
            )}
            <Slider
              label={t.format("ui-sonification-volume")}
              minValue={VOLUME.min}
              maxValue={VOLUME.max}
              step={1}
              value={volume ?? VOLUME.max}
              isDisabled={volume === null}
              formatValue={(value) =>
                t.format("unit-decibel", {
                  style: "symbol",
                  value: { number: value },
                })
              }
              onChange={setVolume}
              onChangeEnd={saveVolume}
            />
            <p className={styles.note}>{t.format("ui-volume-note")}</p>
            <NumberField
              label={t.format("ui-output-latency")}
              description={t.format("ui-output-latency-note")}
              value={
                storedLatencyS === undefined
                  ? Number.NaN
                  : Math.round(storedLatencyS * 1000)
              }
              minValue={LATENCY_MS.min}
              maxValue={LATENCY_MS.max}
              step={1}
              formatOptions={{ style: "unit", unit: "millisecond" }}
              isDisabled={latencyDevice === null}
              onChange={saveLatency}
            />
          </section>
          <section
            aria-labelledby="preferences-profile"
            className={styles.section}
          >
            <h3 id="preferences-profile" className={styles.heading}>
              {t.format("ui-profile")}
            </h3>
            <p id="preferences-profile-now" className={styles.note}>
              {profile === null
                ? t.format("ui-profile-now-none")
                : t.format("ui-profile-now", { name: profile })}
            </p>
            <div className={styles.row}>
              <Button
                aria-describedby="preferences-profile-now"
                onPress={() => {
                  onProfiles?.();
                }}
              >
                {t.format("ui-profiles-open")}
              </Button>
            </div>
          </section>
          <section
            aria-labelledby="preferences-display"
            className={styles.section}
          >
            <h3 id="preferences-display" className={styles.heading}>
              {t.format("ui-display")}
            </h3>
            <Select
              label={t.format("ui-theme")}
              description={t.format("ui-theme-note")}
              value={settings?.theme ?? "system"}
              onChange={(key) => {
                const theme = THEMES.find((name) => name === key);
                if (theme !== undefined) saveTheme(theme);
              }}
              isDisabled={settings === null}
            >
              {THEMES.map((name) => (
                <Option key={name} id={name}>
                  {t.format(THEME_NAMES[name])}
                </Option>
              ))}
            </Select>
            <Switch
              isSelected={settings?.gpu === "highPerformance"}
              isDisabled={!GPU_CHOOSABLE || settings === null}
              description={t.format(
                GPU_CHOOSABLE ? "ui-gpu-restart-hint" : "ui-gpu-unavailable",
              )}
              onChange={saveGpu}
            >
              {t.format("ui-gpu-high-performance")}
            </Switch>
          </section>
          <section
            aria-labelledby="preferences-braille"
            className={styles.section}
          >
            <h3 id="preferences-braille" className={styles.heading}>
              {t.format("ui-braille")}
            </h3>
            {/* The same choice as B in the chart explorer (`modality_toggle`), so the two
                never disagree; the app core refuses to leave no non-visual output. */}
            <Switch
              isSelected={braille}
              isDisabled={client === null}
              onChange={() => {
                if (client === null) return;
                inTurn(client, () =>
                  client.call({
                    command: "modality_toggle",
                    args: { modality: "braille" },
                  }),
                ).then(
                  (reply) => {
                    onEffective?.(reply.settings);
                  },
                  () => undefined,
                );
              }}
            >
              {t.format("ui-braille-output")}
            </Switch>
            {/* B03-T10: unset by default, since a page cannot read the display's size. */}
            <NumberField
              label={t.format("ui-braille-cells")}
              description={t.format("ui-braille-cells-note")}
              value={settings?.braille.cells ?? Number.NaN}
              minValue={1}
              maxValue={160}
              step={1}
              isDisabled={settings === null}
              onChange={(value) => {
                const cells = Number.isFinite(value) ? value : null;
                save((current) => ({
                  ...current,
                  braille: { ...current.braille, cells },
                }));
              }}
            />
          </section>
          <KeyboardPreferences
            settings={settings}
            onChange={(change) => {
              save(change, () => {
                onKeysChange?.();
              });
            }}
          />
          <section
            aria-labelledby="preferences-editor"
            className={styles.section}
          >
            <h3 id="preferences-editor" className={styles.heading}>
              {t.format("ui-spec-editor-section")}
            </h3>
            <Switch
              isSelected={settings?.editor.autoComplete === true}
              isDisabled={settings === null}
              description={t.format("ui-auto-complete-note", {
                key:
                  completeKey === undefined
                    ? t.format("keyboard-no-binding")
                    : displayChord(completeKey, registry.platform),
              })}
              onChange={saveAutoComplete}
            >
              {t.format("ui-auto-complete")}
            </Switch>
          </section>
          <DialogActions>
            <Button onPress={close}>{t.format("ui-close-window")}</Button>
          </DialogActions>
        </>
      )}
    </ModalDialog>
  );
}
