// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";
import type {
  ChannelLimitsInfo,
  ConceptInfo,
  PatchOp as IpcPatchOp,
} from "@sonarithm/ipc";
import { IpcFailure } from "@sonarithm/ipc";
import {
  Button,
  Disclosure,
  DisclosureGroup,
  Option,
  Radio,
  RadioGroup,
  Select,
  Switch,
  ToggleButton,
  ToggleButtonGroup,
  UnitNumberField,
} from "@sonarithm/ui";
import type { Key } from "react-aria-components";
import type { ReactNode } from "react";
import { useMemo, useState } from "react";

import type { RoutedAnnouncer } from "../announcer/announcer.ts";
import { useCommands } from "../commands/context.tsx";
import { useLocalizer } from "../i18n.ts";
import { shownNumber } from "../number-text.ts";
import { effectText, polarityOf } from "../profiles/polarity.ts";
import type { Flip } from "../profiles/useFlip.ts";
import { useSpecContext, useSpecSnapshot } from "../spec/context.ts";
import type { SpecModeName } from "../spec/mode-patch.ts";
import { MODES } from "../spec/mode-patch.ts";
import { setMode } from "../spec/mode.tsx";
import styles from "./inspector.module.css";
import type {
  ChannelModel,
  InspectorModel,
  Json,
  PatchOp,
  RangeValue,
  Setting,
} from "./model.ts";
import { MusicControls } from "./MusicControls.tsx";
import {
  MARKS,
  PITCH_SPACES,
  POLARITIES,
  REFERENCE_KINDS,
  SCALE_TYPES,
  TOGGLES,
  inspectorModel,
  markPatch,
  noScalePatch,
  rangeJson,
  resetPatch,
  setPatch,
  toggleJson,
} from "./model.ts";
import { withProfile } from "./profiled.ts";
import { QUANTIZE } from "./scales.ts";

/**
 * The unit messages for the spec's unit keys, in symbol form for the eye and verbose form for
 * speech (DL-P12). MIDI, cents and milliseconds have no unit message yet, so both forms
 * read "250 ms" (`unit-other`).
 */
const UNIT_MESSAGES: Readonly<Record<string, string>> = {
  hz: "unit-hertz",
  s: "unit-second",
  db: "unit-decibel",
};
const UNIT_SYMBOLS: Readonly<Record<string, string>> = {
  hz: "Hz",
  s: "s",
  ms: "ms",
  db: "dB",
  cents: "cents",
  midi: "MIDI",
};

function formatter(
  t: Localizer,
  unit: string | null,
  style: "symbol" | "verbose" = "symbol",
): (value: number) => string {
  return (value) => {
    const number = shownNumber(value);
    if (unit === null)
      return t.format("unit-other", { value: number, unit: "" }).trim();
    const message = UNIT_MESSAGES[unit];
    return message === undefined
      ? t.format("unit-other", {
          value: number,
          unit: UNIT_SYMBOLS[unit] ?? unit,
        })
      : t.format(message, { style, value: number });
  };
}

/** The model's patch as the app core's type: the same JSON, read-only on the model's side. */
function ipcPatch(patch: readonly PatchOp[]): IpcPatchOp[] {
  return patch.map((op) => ({ ...op }) as IpcPatchOp);
}

/**
 * "Default (SDR-08)." for a value that came from a default, "From your profile." for one that
 * a profile fills in, else nothing: the spec has it.
 */
function defaultNote(
  t: Localizer,
  setting: Setting<unknown> | null,
): string | undefined {
  if (setting?.profile !== undefined) {
    return t.format("ui-inspector-from-profile", { by: setting.profile });
  }
  const rules = setting?.defaultRules;
  if (rules === null || rules === undefined) return undefined;
  return rules.length === 0
    ? t.format("ui-inspector-default-plain")
    : t.format("ui-inspector-default", { detail: rules.join(", ") });
}

/**
 * The control of the setting a Reset button belongs to: the nearest one before the button
 * in its row (its checked choice in a group of choices). Reset moves the focus there first,
 * because the button goes away once the setting is back to its default (#505 review).
 */
function settingControl(button: Element): HTMLElement | null {
  const usable = (element: Element): element is HTMLElement =>
    element instanceof HTMLElement &&
    element.tabIndex >= 0 &&
    !element.matches(":disabled") &&
    element.closest('[aria-hidden="true"]') === null;
  const controls =
    'input, button, select, textarea, [role="spinbutton"], [tabindex]';
  for (
    let node = button.previousElementSibling;
    node !== null;
    node = node.previousElementSibling
  ) {
    const checked = [
      ...node.querySelectorAll('[aria-checked="true"], [aria-pressed="true"]'),
    ].find(usable);
    if (checked !== undefined) return checked;
    if (node.matches(controls) && usable(node)) return node;
    const first = [...node.querySelectorAll(controls)].find(usable);
    if (first !== undefined) return first;
  }
  return null;
}

function joined(...parts: readonly (string | undefined)[]): string | undefined {
  const text = parts
    .filter((p): p is string => p !== undefined && p !== "")
    .join(" ");
  return text === "" ? undefined : text;
}

/**
 * The Inspector region (B05-T02; keyboard-and-navigation §5.8, design-language §11): the
 * spec's settings grouped by engine in disclosure sections, each title saying what it holds
 * first and the engine second ("Mapping, NUMISONA"; engine-identity §7). Every value shows and
 * says its unit and range; a value that came from a default says so with its rule, one that a
 * profile fills in says that, and one of the spec can be reset. Each change is one labelled,
 * undoable `spec_apply` patch, so Undo names it.
 *
 * What it shows is the spec as the compiler reads it (`spec_effective`), so it matches what
 * will sound; the controls speak for themselves, and the inspector adds speech only for a
 * reset and for an edit the app core refused.
 */
export function Inspector({
  announcer,
  dataFields,
  flip,
}: {
  readonly announcer: RoutedAnnouncer;
  readonly dataFields: readonly string[];
  /** The flip that the listener's profile keeps (SDR-15; B05-T10). */
  readonly flip: Flip;
}) {
  const t = useLocalizer();
  const registry = useCommands();
  const context = useSpecContext();
  const snapshot = useSpecSnapshot(context?.store ?? null);
  const effective = snapshot.effective;
  const model = useMemo(() => {
    const spec =
      effective === null ? null : inspectorModel(effective, dataFields);
    return spec === null
      ? null
      : withProfile(spec, flip.inUse?.effective ?? []);
  }, [effective, dataFields, flip.inUse]);
  const session = useMemo((): Json => {
    try {
      return snapshot.text === null
        ? null
        : (JSON.parse(snapshot.text) as Json);
    } catch {
      return null;
    }
  }, [snapshot.text]);
  const [trackIndex, setTrackIndex] = useState(0);
  const say = (text: string, assertive = false) => {
    announcer.announce({ text, assertive });
  };

  if (model === null || effective === null) {
    return (
      <div className={styles.inspector}>
        <p className={styles.none}>{t.format("ui-inspector-no-spec")}</p>
        <div>
          <Button
            onPress={() => {
              registry.run("data.quickSpec");
            }}
          >
            {t.format("command-data-quick-spec")}
          </Button>
        </div>
      </div>
    );
  }

  /** Writes `value` at the setting's pointer, as one undoable edit named after it. */
  const write = (setting: Setting<unknown>, name: string, value: Json) => {
    const store = context?.store;
    if (store === undefined || session === null) return;
    store
      .patch(
        ipcPatch(setPatch(session, setting.pointer, value)),
        t.format("ui-edit-set", { name }),
      )
      .catch((error: unknown) => {
        say(
          t.format("ui-inspector-refused", {
            cause: error instanceof IpcFailure ? error.message : String(error),
          }),
          true,
        );
      });
  };
  /** Sets a track's mark, and says which settings went because the mark cannot take them. */
  const writeMark = (index: number, mark: string) => {
    const store = context?.store;
    if (store === undefined || session === null) return;
    const { patch, removed } = markPatch(session, index, mark);
    const names = [
      ...removed.channels.map((channel) => t.format(`ui-channel-${channel}`)),
      ...(removed.audify ? [t.format("ui-inspector-audify-settings")] : []),
    ];
    store
      .patch(
        ipcPatch(patch),
        t.format("ui-edit-set", { name: t.format("ui-inspector-mark") }),
      )
      .then(
        () => {
          if (names.length === 0) return;
          say(
            t.format("ui-inspector-mark-removed", { names: names.join(", ") }),
          );
        },
        (error: unknown) => {
          say(
            t.format("ui-inspector-refused", {
              cause:
                error instanceof IpcFailure ? error.message : String(error),
            }),
            true,
          );
        },
      );
  };
  /** Sets the scale by its name, or takes it away with `null` (SDR-10; C04-T09). */
  const writeScale = (scale: string | null) => {
    const store = context?.store;
    if (store === undefined || session === null) return;
    store
      .patch(
        ipcPatch(
          scale === null
            ? noScalePatch(session)
            : setPatch(session, `${QUANTIZE}/scale`, scale),
        ),
        t.format("ui-edit-set", { name: t.format("ui-music-scale") }),
      )
      .catch((error: unknown) => {
        say(
          t.format("ui-inspector-refused", {
            cause: error instanceof IpcFailure ? error.message : String(error),
          }),
          true,
        );
      });
  };
  const reset = (setting: Setting<unknown>, name: string) => {
    const store = context?.store;
    if (store === undefined || session === null) return;
    const patch = resetPatch(session, setting.whole);
    if (patch.length === 0) return;
    store.patch(ipcPatch(patch), t.format("ui-edit-reset", { name })).then(
      () => {
        say(t.format("ui-inspector-reset-done", { name }));
      },
      (error: unknown) => {
        say(
          t.format("ui-inspector-refused", {
            cause: error instanceof IpcFailure ? error.message : String(error),
          }),
          true,
        );
      },
    );
  };
  // Diagnostics of the latest check at or under a pointer: shown beside its control.
  const problem = (path: string): string | undefined =>
    snapshot.checked?.diagnostics.find(
      (d) => d.severity === "error" && d.pointer?.startsWith(path) === true,
    )?.message;

  const editable = model.editable;
  const track = model.tracks[Math.min(trackIndex, model.tracks.length - 1)];
  const writeMode = (mode: SpecModeName | null) => {
    const store = context?.store;
    if (store !== undefined) setMode(store, t, mode, say);
  };
  const resetButton = (
    setting: Setting<unknown> | null,
    name: string,
    onReset = reset,
  ) =>
    setting?.defaultRules === null && editable ? (
      <Button
        onPress={(event) => {
          settingControl(event.target)?.focus();
          onReset(setting, name);
        }}
      >
        {t.format("ui-inspector-reset", { name })}
      </Button>
    ) : null;

  return (
    <div className={styles.inspector} data-scope="inspector">
      {!editable && (
        <p className={styles.note}>{t.format("ui-inspector-migrated")}</p>
      )}
      <DisclosureGroup allowsMultipleExpanded>
        <Disclosure id="mapping" title={t.format("ui-section-mapping")}>
          {model.tracks.length > 1 && (
            <Select
              label={t.format("ui-inspector-track")}
              value={String(track?.index ?? 0)}
              onChange={(key: Key | null) => {
                if (key !== null) setTrackIndex(Number(key));
              }}
            >
              {model.tracks.map((each) => (
                <Option key={each.index} id={String(each.index)}>
                  {each.id}
                </Option>
              ))}
            </Select>
          )}
          {track !== undefined && (
            <>
              <Select
                label={t.format("ui-inspector-mark")}
                value={track.mark.value}
                isDisabled={!editable}
                {...optional("description", defaultNote(t, track.mark))}
                onChange={(key: Key | null) => {
                  if (key !== null && key !== track.mark.value) {
                    writeMark(track.index, String(key));
                  }
                }}
              >
                {MARKS.map((mark) => (
                  <Option key={mark} id={mark}>
                    {t.format(`ui-mark-${mark}`)}
                  </Option>
                ))}
              </Select>
              {track.channels.map((channel) => (
                <ChannelControls
                  key={channel.name}
                  channel={channel}
                  model={model}
                  concepts={effective.concepts}
                  limits={effective.channels.find(
                    (c) => c.channel === channel.name,
                  )}
                  dataFields={dataFields}
                  editable={editable}
                  write={write}
                  resetButton={resetButton}
                  problem={problem}
                  say={say}
                  flip={flip}
                />
              ))}
            </>
          )}
        </Disclosure>
        <Disclosure id="concepts" title={t.format("ui-section-concepts")}>
          {model.fields.map((field) => {
            const name = t.format("ui-inspector-concept", { name: field.name });
            const row = effective.concepts.find(
              (c) => c.id === field.concept.value,
            );
            return (
              <div key={field.name} className={styles.row}>
                <Select
                  label={name}
                  value={field.concept.value ?? ""}
                  isDisabled={!editable}
                  {...(row?.flagged === true
                    ? { description: t.format("ui-concept-flagged") }
                    : {})}
                  onChange={(key: Key | null) => {
                    if (key === null || key === (field.concept.value ?? ""))
                      return;
                    if (key === "") reset(field.concept, name);
                    else write(field.concept, name, String(key));
                  }}
                >
                  <Option id="">{t.format("ui-concept-none")}</Option>
                  {effective.concepts.map((concept) => (
                    <Option key={concept.id} id={concept.id}>
                      {concept.id}
                    </Option>
                  ))}
                </Select>
              </div>
            );
          })}
        </Disclosure>
        <Disclosure id="cues" title={t.format("ui-section-cues")}>
          {model.ticks !== null && (
            <div className={styles.row}>
              <Select
                label={t.format("ui-inspector-ticks")}
                value={model.ticks.value}
                isDisabled={!editable}
                {...optional("description", defaultNote(t, model.ticks))}
                onChange={(key: Key | null) => {
                  if (
                    key !== null &&
                    model.ticks !== null &&
                    key !== model.ticks.value
                  ) {
                    write(
                      model.ticks,
                      t.format("ui-inspector-ticks"),
                      toggleJson(String(key)),
                    );
                  }
                }}
              >
                {TOGGLES.map((choice) => (
                  <Option key={choice} id={choice}>
                    {t.format(`ui-toggle-${choice}`)}
                  </Option>
                ))}
              </Select>
              {resetButton(model.ticks, t.format("ui-inspector-ticks"))}
            </div>
          )}
          {model.reference !== null && (
            <div className={styles.row}>
              <Select
                label={t.format("ui-inspector-reference")}
                value={model.reference.value}
                isDisabled={!editable}
                {...optional("description", defaultNote(t, model.reference))}
                onChange={(key: Key | null) => {
                  if (
                    key !== null &&
                    model.reference !== null &&
                    key !== model.reference.value
                  ) {
                    write(
                      model.reference,
                      t.format("ui-inspector-reference"),
                      String(key),
                    );
                  }
                }}
              >
                {REFERENCE_KINDS.map((kind) => (
                  <Option key={kind} id={kind}>
                    {t.format(`ui-reference-${kind}`)}
                  </Option>
                ))}
              </Select>
              {resetButton(model.reference, t.format("ui-inspector-reference"))}
            </div>
          )}
          {model.pointsPerSecond !== null && (
            <div className={styles.row}>
              <UnitNumberField
                label={t.format("ui-inspector-pace")}
                value={model.pointsPerSecond.value}
                unit={null}
                formatValue={(value) =>
                  t.format("ui-inspector-pace-value", {
                    value: shownNumber(value, 2),
                  })
                }
                speakValue={(value) =>
                  t.format("ui-inspector-pace-value", {
                    value: shownNumber(value, 2),
                  })
                }
                minValue={0.01}
                step={0.5}
                isDisabled={!editable}
                {...optional(
                  "description",
                  defaultNote(t, model.pointsPerSecond),
                )}
                {...optional(
                  "errorMessage",
                  problem(model.pointsPerSecond.whole),
                )}
                invalidMessage={t.format("ui-inspector-pace-not-a-number")}
                onChange={(value) => {
                  if (model.pointsPerSecond !== null) {
                    write(
                      model.pointsPerSecond,
                      t.format("ui-inspector-pace"),
                      value,
                    );
                  }
                }}
              />
              {resetButton(
                model.pointsPerSecond,
                t.format("ui-inspector-pace"),
              )}
            </div>
          )}
        </Disclosure>
        <Disclosure id="music" title={t.format("ui-section-music")}>
          <MusicControls
            store={context?.store ?? null}
            track={track}
            model={model}
            instruments={effective.instruments}
            editable={editable}
            note={(setting) => defaultNote(t, setting)}
            writeInstrument={(name) => {
              if (track !== undefined) {
                write(track.instrument, t.format("ui-instrument"), name);
              }
            }}
            resetInstrument={resetButton(
              track?.instrument ?? null,
              t.format("ui-instrument"),
            )}
            writeScale={writeScale}
            toPresentation={() => {
              writeMode("presentation");
            }}
            say={say}
          />
        </Disclosure>
        <Disclosure id="mode" title={t.format("ui-section-mode")}>
          {/* The mode switch (B05-T06; SDR-36): one undoable edit, which the app core says
              with E-MODE and logs. */}
          <div className={styles.row}>
            <RadioGroup
              label={t.format("ui-section-mode")}
              value={model.mode.value}
              isDisabled={!editable}
              {...optional(
                "description",
                joined(
                  t.format("ui-mode-effect", { mode: model.mode.value }),
                  defaultNote(t, model.mode),
                ),
              )}
              onChange={(value) => {
                const mode = MODES.find((m) => m === value);
                if (mode !== undefined) writeMode(mode);
              }}
            >
              {MODES.map((mode) => (
                <Radio key={mode} value={mode}>
                  {t.format(`ui-mode-${mode}`)}
                </Radio>
              ))}
            </RadioGroup>
            {resetButton(model.mode, t.format("ui-section-mode"), () => {
              writeMode(null);
            })}
          </div>
        </Disclosure>
      </DisclosureGroup>
    </div>
  );
}

/** `{ [key]: value }` when the value is set, for optional props under exact types. */
function optional<K extends string>(
  key: K,
  value: string | undefined,
): Partial<Record<K, string>> {
  return value === undefined ? {} : ({ [key]: value } as Record<K, string>);
}

/** The controls of one channel: field, range, polarity, scale and (pitch) space. */
function ChannelControls({
  channel,
  model,
  concepts,
  limits,
  dataFields,
  editable,
  write,
  resetButton,
  problem,
  say,
  flip,
}: {
  readonly channel: ChannelModel;
  readonly flip: Flip;
  readonly model: InspectorModel;
  readonly concepts: readonly ConceptInfo[];
  readonly limits: ChannelLimitsInfo | undefined;
  readonly dataFields: readonly string[];
  readonly editable: boolean;
  readonly write: (
    setting: Setting<unknown>,
    name: string,
    value: Json,
  ) => void;
  readonly resetButton: (
    setting: Setting<unknown> | null,
    name: string,
  ) => ReactNode;
  readonly problem: (path: string) => string | undefined;
  /** Says a short note politely (the announcer). */
  readonly say: (text: string) => void;
}) {
  const t = useLocalizer();
  const name = t.format(`ui-channel-${channel.name}`);
  const fieldConcept = model.fields.find((f) => f.name === channel.field.value)
    ?.concept.value;
  const auto =
    concepts.find((c) => c.id === fieldConcept)?.autoPolarity ?? "positive";
  // Only the pitch follows a profile's polarity (ADR-0020 §3).
  const flipField = channel.name === "pitch" ? channel.field.value : null;
  const profiled =
    flipField === null ? null : polarityOf(flip.inUse, flipField);
  const stated =
    (channel.polarity?.value === "auto" ? auto : channel.polarity?.value) ===
    "negative"
      ? "negative"
      : "positive";
  return (
    <section
      className={styles.channel}
      aria-labelledby={`channel-${channel.name}`}
    >
      <h4 id={`channel-${channel.name}`} className={styles.heading}>
        {name}
      </h4>
      {channel.field.value !== null && (
        <Select
          label={t.format("ui-inspector-field")}
          value={channel.field.value}
          isDisabled={!editable}
          onChange={(key: Key | null) => {
            if (key !== null && key !== channel.field.value) {
              write(channel.field, t.format("ui-inspector-field"), String(key));
            }
          }}
        >
          {[...new Set([...dataFields, channel.field.value])].map((field) => (
            <Option key={field} id={field}>
              {field}
            </Option>
          ))}
        </Select>
      )}
      {channel.range !== null && (
        <RangeControls
          say={say}
          name={name}
          range={channel.range}
          limits={limits}
          editable={editable}
          onChange={(next) => {
            if (channel.range !== null) {
              write(
                channel.range,
                t.format("ui-inspector-range", { name }),
                rangeJson(next),
              );
            }
          }}
          problem={problem(channel.range.pointer)}
          resetButton={resetButton(
            channel.range,
            t.format("ui-inspector-range", { name }),
          )}
        />
      )}
      {channel.polarity !== null && (
        <div className={styles.polarity}>
          <ToggleButtonGroup
            label={t.format("ui-inspector-polarity", { name })}
            selectionMode="single"
            disallowEmptySelection
            isDisabled={!editable}
            selectedKeys={[channel.polarity.value]}
            onSelectionChange={(keys) => {
              const [key] = [...keys];
              if (
                key !== undefined &&
                channel.polarity !== null &&
                key !== channel.polarity.value
              ) {
                write(
                  channel.polarity,
                  t.format("ui-inspector-polarity", { name }),
                  String(key),
                );
              }
            }}
          >
            {POLARITIES.map((polarity) => (
              <ToggleButton key={polarity} id={polarity}>
                {t.format(`ui-polarity-${polarity}`)}
              </ToggleButton>
            ))}
          </ToggleButtonGroup>
          <p className={styles.note}>
            {joined(
              (flipField === null || profiled === null
                ? null
                : effectText(t, flipField, stated, profiled)) ??
                (channel.polarity.value === "auto"
                  ? t.format(`ui-polarity-effect-auto-${auto}`)
                  : t.format(`ui-polarity-effect-${channel.polarity.value}`)),
              defaultNote(t, channel.polarity),
            )}
          </p>
          {resetButton(
            channel.polarity,
            t.format("ui-inspector-polarity", { name }),
          )}
          {flipField !== null && profiled !== null && (
            <Switch
              isSelected={profiled.flipped}
              description={
                joined(
                  t.format("ui-flip-note", { field: flipField }),
                  profiled.decided?.by === "project" &&
                    profiled.decided.direction !== stated
                    ? t.format("ui-flip-project", { field: flipField })
                    : undefined,
                ) ?? ""
              }
              onChange={() => {
                flip.flip(flipField);
              }}
            >
              {t.format("ui-flip", { field: flipField })}
            </Switch>
          )}
        </div>
      )}
      {channel.scaleType !== null && (
        <div className={styles.row}>
          <Select
            label={t.format("ui-inspector-scale", { name })}
            value={channel.scaleType.value}
            isDisabled={!editable}
            {...optional("description", defaultNote(t, channel.scaleType))}
            onChange={(key: Key | null) => {
              if (
                key !== null &&
                channel.scaleType !== null &&
                key !== channel.scaleType.value
              ) {
                write(
                  channel.scaleType,
                  t.format("ui-inspector-scale", { name }),
                  String(key),
                );
              }
            }}
          >
            {SCALE_TYPES.map((scale) => (
              <Option key={scale} id={scale}>
                {t.format(`ui-scale-${scale}`)}
              </Option>
            ))}
          </Select>
          {resetButton(
            channel.scaleType,
            t.format("ui-inspector-scale", { name }),
          )}
        </div>
      )}
      {channel.space !== null && (
        <div className={styles.row}>
          <Select
            label={t.format("ui-inspector-space")}
            value={channel.space.value}
            isDisabled={!editable}
            {...optional("description", defaultNote(t, channel.space))}
            onChange={(key: Key | null) => {
              if (
                key !== null &&
                channel.space !== null &&
                key !== channel.space.value
              ) {
                write(
                  channel.space,
                  t.format("ui-inspector-space"),
                  String(key),
                );
              }
            }}
          >
            {PITCH_SPACES.map((space) => (
              <Option key={space} id={space}>
                {t.format(`ui-space-${space}`)}
              </Option>
            ))}
          </Select>
          {resetButton(channel.space, t.format("ui-inspector-space"))}
        </div>
      )}
    </section>
  );
}

/** A range's low and high bounds, each with its unit and the channel's limits. */
function RangeControls({
  name,
  range,
  limits,
  editable,
  onChange,
  problem,
  resetButton,
  say,
}: {
  readonly say: (text: string) => void;
  readonly name: string;
  readonly range: Setting<RangeValue>;
  readonly limits: ChannelLimitsInfo | undefined;
  readonly editable: boolean;
  readonly onChange: (range: RangeValue) => void;
  readonly problem: string | undefined;
  readonly resetButton: ReactNode;
}) {
  const t = useLocalizer();
  const { unit } = range.value;
  const format = formatter(t, unit);
  const speak = formatter(t, unit, "verbose");
  // The validator's limits are in the base unit (Hz, s, dB); they apply as they are when the
  // range is written in that unit.
  const base = unit === null || unit === "hz" || unit === "s" || unit === "db";
  const min = base ? (limits?.min ?? undefined) : undefined;
  const max = base ? (limits?.max ?? undefined) : undefined;
  const limitText =
    min !== undefined && max !== undefined
      ? t.format("ui-inspector-range-limits", {
          from: format(min),
          to: format(max),
        })
      : min !== undefined
        ? t.format("ui-inspector-range-at-least", { from: format(min) })
        : max !== undefined
          ? t.format("ui-inspector-range-at-most", { to: format(max) })
          : undefined;
  const description = joined(limitText, defaultNote(t, range));
  const invalid =
    unit === null
      ? t.format("ui-inspector-not-a-number-plain")
      : t.format("ui-inspector-not-a-number", {
          unit: UNIT_SYMBOLS[unit] ?? unit,
        });
  const shared = {
    unit: unit as "hz" | "midi" | "cents" | "s" | "ms" | "db" | null,
    formatValue: format,
    speakValue: speak,
    isDisabled: !editable,
    invalidMessage: invalid,
    // Whole numbers step by one; an exclusive minimum is one step above it (the validator's
    // `integer` and `minExclusive`, 03 §2).
    step:
      limits?.integer === true
        ? 1
        : unit === "hz"
          ? 10
          : unit === null
            ? 0.1
            : 1,
    integer: limits?.integer === true && base,
    minExclusive: limits?.minExclusive === true && base,
    // A typed value that was outside the limits or not whole is said as it was kept.
    onAdjusted: (value: number) => {
      say(t.format("ui-inspector-adjusted", { value: speak(value) }));
    },
    ...optional("description", description),
    ...(min === undefined ? {} : { minValue: min }),
    ...(max === undefined ? {} : { maxValue: max }),
  };
  return (
    <div className={styles.row}>
      <UnitNumberField
        {...shared}
        label={t.format("ui-inspector-range-low", { name })}
        value={range.value.low}
        {...optional("errorMessage", problem)}
        onChange={(low) => {
          onChange({ ...range.value, low });
        }}
      />
      <UnitNumberField
        {...shared}
        label={t.format("ui-inspector-range-high", { name })}
        value={range.value.high}
        onChange={(high) => {
          onChange({ ...range.value, high });
        }}
      />
      {resetButton}
    </div>
  );
}
