// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { MarkPreference, PartName, Profile } from "@sonarithm/ipc";
import {
  Button,
  Option,
  ReorderableList,
  Select,
  Switch,
  TextField,
  UnitNumberField,
} from "@sonarithm/ui";
import { useEffect, useId, useRef, useState } from "react";

import { useLocalizer } from "../i18n.ts";
import {
  DEFAULT_PACE,
  DEFAULT_RANGE,
  MAX_PACE,
  MIN_PACE,
  RANGE_LIMITS,
  USUAL_ORDER,
  flippedFields,
  hertz,
  instrumentName,
  partName,
  plain,
  pointsPerSecond,
  withOrder,
  withSound,
  withoutFlip,
} from "./model.ts";
import styles from "./profiles.module.css";

/** The option for a value the profile leaves to the spec. */
const AS_SPEC = "as-spec";

/**
 * The settings of a profile of one's own (B05-T10; SDR-38, A11Y-12), each saved at once and
 * said once. Mounted for each profile. One that was just made has the focus on its name.
 */
export function ProfileSettings({
  profile,
  instruments,
  onSave,
  onSay,
}: {
  readonly profile: Profile;
  /** The names of the library's instruments. */
  readonly instruments: readonly string[];
  /** Saves `next` and says `said`; resolves with whether it was saved. */
  readonly onSave: (next: Profile, said: string) => Promise<boolean>;
  readonly onSay: (text: string) => void;
}) {
  const t = useLocalizer();
  const heading = useId();
  const { sound } = profile;
  const [name, setName] = useState(profile.name);
  // A typed value outside the limits was changed to the nearest allowed one: said with the
  // sentence that says it is saved, or alone when that is the value there was.
  const adjusted = useRef<string | null>(null);
  const saved = (setting: string, value: string) => {
    const nearest = adjusted.current;
    adjusted.current = null;
    return [
      ...(nearest === null
        ? []
        : [t.format("ui-inspector-adjusted", { value: nearest })]),
      t.format("ui-profile-saved", { setting, value, name: profile.name }),
    ].join(" ");
  };
  const setAdjusted = (value: string) => {
    adjusted.current = value;
    // The field calls `onChange` at once if the value is another one, which takes it.
    queueMicrotask(() => {
      if (adjusted.current === null) return;
      adjusted.current = null;
      onSay(t.format("ui-inspector-adjusted", { value }));
    });
  };
  const asSpec = t.format("ui-profile-as-spec");

  const rename = () => {
    const next = name.trim();
    if (next === "" || next === profile.name) {
      setName(profile.name);
      return;
    }
    void onSave(
      { ...profile, name: next },
      t.format("ui-profile-renamed", { name: next }),
    ).then((saved) => {
      if (!saved) setName(profile.name);
    });
  };

  const range = sound.pitchRange?.hz ?? null;
  const setRange = (hz: [number, number] | null) => {
    void onSave(
      withSound(profile, { pitchRange: hz === null ? null : { hz } }),
      saved(
        t.format("ui-profile-range"),
        hz === null
          ? asSpec
          : t.format("ui-profile-range-value", {
              low: hertz(t, hz[0]),
              high: hertz(t, hz[1]),
            }),
      ),
    );
  };
  const pace = sound.pace?.pointsPerSecond ?? null;
  const setPace = (value: number | null) => {
    void onSave(
      withSound(profile, {
        pace: value === null ? null : { pointsPerSecond: value },
      }),
      saved(
        t.format("ui-profile-rate"),
        value === null ? asSpec : pointsPerSecond(t, value),
      ),
    );
  };
  const order = profile.interaction.partOrder ?? null;
  const spokenHertz = (value: number) => hertz(t, value, "verbose");
  const invalid = (unit: string) =>
    t.format("ui-inspector-not-a-number", { unit });
  const flipped = flippedFields(profile);

  // A new profile starts at its name; the button that made it is gone.
  const section = useRef<HTMLElement>(null);
  useEffect(() => {
    if (document.activeElement === document.body) {
      section.current?.querySelector("input")?.focus();
    }
  }, []);

  return (
    <section ref={section} aria-labelledby={heading} className={styles.section}>
      <h3 id={heading} className={styles.heading}>
        {t.format("ui-profile-settings")}
      </h3>
      <p className={styles.note}>{t.format("ui-profile-saved-at-once")}</p>
      <TextField
        label={t.format("ui-profile-name")}
        value={name}
        maxLength={100}
        onChange={setName}
        onBlur={rename}
        onKeyDown={(event) => {
          if (event.key === "Enter") rename();
        }}
        autoComplete="off"
      />
      <Select
        label={t.format("ui-profile-instrument")}
        value={sound.timbre ?? AS_SPEC}
        onChange={(key) => {
          if (key === null) return;
          const timbre = key === AS_SPEC ? null : String(key);
          void onSave(
            withSound(profile, { timbre }),
            saved(
              t.format("ui-profile-instrument"),
              timbre === null ? asSpec : instrumentName(t, timbre),
            ),
          );
        }}
      >
        <Option id={AS_SPEC}>{asSpec}</Option>
        {[
          ...new Set([
            ...instruments,
            // One from elsewhere stays to be seen, though the mallet plays for it.
            ...(sound.timbre ? [sound.timbre] : []),
          ]),
        ].map((id) => (
          <Option key={id} id={id}>
            {instrumentName(t, id)}
          </Option>
        ))}
      </Select>
      <Select
        label={t.format("ui-profile-marks")}
        description={t.format("ui-profile-marks-note")}
        value={sound.marks ?? AS_SPEC}
        onChange={(key) => {
          if (key === null) return;
          const marks = key === AS_SPEC ? null : (key as MarkPreference);
          void onSave(
            withSound(profile, { marks }),
            saved(
              t.format("ui-profile-marks"),
              marks === null ? asSpec : t.format(`ui-profile-marks-${marks}`),
            ),
          );
        }}
      >
        <Option id={AS_SPEC}>{asSpec}</Option>
        {(["discrete", "continuous"] as const).map((marks) => (
          <Option key={marks} id={marks}>
            {t.format(`ui-profile-marks-${marks}`)}
          </Option>
        ))}
      </Select>
      <Switch
        isSelected={range !== null}
        onChange={(own) => {
          setRange(own ? [...DEFAULT_RANGE] : null);
        }}
      >
        {t.format("ui-profile-range-own")}
      </Switch>
      {range !== null && (
        <div className={styles.row}>
          <UnitNumberField
            label={t.format("ui-profile-range-low")}
            unit="hz"
            value={range[0]}
            minValue={RANGE_LIMITS[0]}
            maxValue={range[1] - 1}
            formatValue={(value) => hertz(t, value)}
            speakValue={spokenHertz}
            invalidMessage={invalid("Hz")}
            onAdjusted={(value) => {
              setAdjusted(hertz(t, value));
            }}
            onChange={(low) => {
              setRange([low, range[1]]);
            }}
          />
          <UnitNumberField
            label={t.format("ui-profile-range-high")}
            unit="hz"
            value={range[1]}
            minValue={range[0] + 1}
            maxValue={RANGE_LIMITS[1]}
            formatValue={(value) => hertz(t, value)}
            speakValue={spokenHertz}
            invalidMessage={invalid("Hz")}
            onAdjusted={(value) => {
              setAdjusted(hertz(t, value));
            }}
            onChange={(high) => {
              setRange([range[0], high]);
            }}
          />
        </div>
      )}
      <Switch
        isSelected={pace !== null}
        onChange={(own) => {
          setPace(own ? DEFAULT_PACE : null);
        }}
      >
        {t.format("ui-profile-rate-own")}
      </Switch>
      {pace !== null && (
        <UnitNumberField
          label={t.format("ui-profile-rate-field")}
          unit={null}
          value={pace}
          minValue={MIN_PACE}
          maxValue={MAX_PACE}
          step={0.5}
          formatValue={(value) => plain(t, value)}
          speakValue={(value) => pointsPerSecond(t, value)}
          invalidMessage={invalid("points/s")}
          onAdjusted={(value) => {
            setAdjusted(pointsPerSecond(t, value));
          }}
          onChange={setPace}
        />
      )}
      {(["terse", "verbose"] as const).map((verbosity) => {
        const parts = (order ?? USUAL_ORDER)[verbosity];
        const label = t.format(`ui-profile-order-${verbosity}`);
        return (
          <div key={verbosity} className={styles.section}>
            <h4 className={styles.heading}>{label}</h4>
            <ReorderableList
              label={label}
              items={parts.map((part) => ({
                id: part,
                name: partName(t, part),
              }))}
              labels={{
                reorder: (part) => t.format("ui-reorder", { name: part }),
                moveUp: (part) => t.format("ui-move-up", { name: part }),
                moveDown: (part) => t.format("ui-move-down", { name: part }),
              }}
              onReorder={(keys, moved) => {
                const next = keys as PartName[];
                void onSave(
                  withOrder(profile, {
                    ...(order ?? USUAL_ORDER),
                    [verbosity]: next,
                  }),
                  t.format("ui-profile-part-moved", {
                    setting: partName(t, moved as PartName),
                    position: { number: next.indexOf(moved as PartName) + 1 },
                    count: { number: next.length },
                    name: profile.name,
                  }),
                );
              }}
            />
          </div>
        );
      })}
      {order !== null && (
        <div className={styles.row}>
          <Button
            onPress={() => {
              void onSave(
                withOrder(profile, null),
                saved(
                  t.format("ui-announcement-parts"),
                  t.format("ui-profile-order-usual"),
                ),
              );
            }}
          >
            {t.format("ui-profile-order-usual")}
          </Button>
        </div>
      )}
      {flipped.length > 0 && (
        <div className={styles.section}>
          <h4 className={styles.heading}>{t.format("ui-profile-flipped")}</h4>
          <p className={styles.note}>{t.format("ui-profile-flipped-note")}</p>
          <div className={styles.row}>
            {flipped.map((field) => (
              <Button
                key={field}
                onPress={() => {
                  void onSave(
                    withoutFlip(profile, field),
                    t.format("ui-profile-unflipped", {
                      field,
                      name: profile.name,
                    }),
                  );
                }}
              >
                {t.format("ui-profile-flipped-remove", { field })}
              </Button>
            ))}
          </div>
        </div>
      )}
    </section>
  );
}
