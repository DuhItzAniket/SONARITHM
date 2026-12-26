// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type {
  Client,
  LiveSound,
  StreamFieldsInfo,
  StreamInfo,
} from "@sonarithm/ipc";
import {
  Button,
  DialogActions,
  ModalDialog,
  NumberField,
  Radio,
  RadioGroup,
  Switch,
} from "@sonarithm/ui";
import { useEffect, useId, useRef, useState } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useLocalizer } from "../i18n.ts";
import { FieldPickers } from "../quick/FieldPickers.tsx";
import { heardFields, nothingToHear, streamName, timeFields } from "./model.ts";
import styles from "./streams.module.css";

/** How often the setup asks whether enough rows have come to suggest a sound. */
const ASK_MS = 1000;

/** The stream to set up, with what its rows held when the setup was asked for. */
export interface SetupRequest {
  readonly stream: StreamInfo;
  readonly first: StreamFieldsInfo;
  /** Whether the project's spec plays a stream whose sound can be kept for this one. */
  readonly canKeep: boolean;
  /** Whether the project has a spec, which this replaces. */
  readonly replaces: boolean;
}

/**
 * Makes the spec for `sound` (`null` keeps the project's) and starts listening. Resolves
 * with why it could not, or `null`. `cancelled` says whether the dialog has been closed.
 */
export type Begin = (
  stream: StreamInfo,
  sound: LiveSound | null,
  cancelled: () => boolean,
) => Promise<string | null>;

/**
 * What to hear of a live stream ("Listen live"; keyboard §5.16): the value, the time, the
 * range and whether unusual values chime. The app core suggests all of it from the rows
 * received (`stream_fields`) and writes the spec (`spec_live`).
 *
 * The fields are filled once, from the first suggestion, and then stay: rows that come later
 * change nothing under a person who is choosing. Until then the focus stays on Cancel, and
 * the first data is said once. With a suggestion at the start, the focus is on Listen live,
 * described by what it will do, so Enter alone is enough.
 */
export function ListenDialog({
  request,
  client,
  announcer,
  begin,
  onClose,
}: {
  readonly request: SetupRequest | null;
  readonly client: Client | null;
  readonly announcer: Announcer;
  readonly begin: Begin;
  readonly onClose: () => void;
}) {
  const t = useLocalizer();
  return (
    <ModalDialog
      title={t.format("ui-listen-title", {
        name: request === null ? "" : streamName(t, request.stream),
      })}
      isOpen={request !== null}
      isDismissable={false}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      {(close) =>
        request !== null &&
        client !== null && (
          <ListenForm
            key={request.stream.id}
            request={request}
            client={client}
            announcer={announcer}
            begin={begin}
            close={close}
          />
        )
      }
    </ModalDialog>
  );
}

function ListenForm({
  request: { stream, first, canKeep, replaces },
  client,
  announcer,
  begin,
  close,
}: {
  readonly request: SetupRequest;
  readonly client: Client;
  readonly announcer: Announcer;
  readonly begin: Begin;
  readonly close: () => void;
}) {
  const t = useLocalizer();
  const note = useId();
  const [keep, setKeep] = useState(canKeep);
  // What the rows hold, as far as is known; frozen once there is a suggestion.
  const [info, setInfo] = useState(first);
  const [sound, setSound] = useState(first.suggested);
  const [failure, setFailure] = useState<string | null>(null);
  const [lost, setLost] = useState(false);
  const silent = nothingToHear(info);
  const waiting = sound === null && !silent && !lost;
  // Where the focus starts, which does not change when the data comes.
  const [startsReady] = useState(canKeep || first.suggested !== null);

  const keeps = useRef(keep);
  useEffect(() => {
    keeps.current = keep;
  });
  useEffect(() => {
    if (!waiting) return;
    let live = true;
    const timer = window.setInterval(() => {
      client.call({ command: "stream_fields", args: { id: stream.id } }).then(
        (next) => {
          if (!live) return;
          setInfo(next);
          if (next.suggested === null) return;
          live = false;
          setSound(next.suggested);
          // It means nothing to someone who keeps the project's sound.
          if (keeps.current) return;
          announcer.announce({
            text: t.format("ui-listen-arrived"),
            assertive: false,
          });
        },
        (error: unknown) => {
          if (!live) return;
          live = false;
          // The stream has been stopped: nothing more will come.
          setLost(true);
          setFailure(error instanceof Error ? error.message : String(error));
        },
      );
    }, ASK_MS);
    return () => {
      live = false;
      window.clearInterval(timer);
    };
  }, [waiting, client, stream.id, announcer, t]);

  const gone = useRef(false);
  useEffect(() => {
    gone.current = false;
    return () => {
      gone.current = true;
    };
  }, []);
  // A press while listening is being started does nothing; no button is disabled under the
  // focus.
  const busy = useRef(false);
  const start = async () => {
    if (busy.current || (!keep && sound === null)) return;
    if (!keep && sound !== null && !(sound.domain[0] < sound.domain[1])) {
      setFailure(t.format("ui-listen-range-wrong"));
      return;
    }
    busy.current = true;
    setFailure(null);
    const problem = await begin(
      stream,
      keep ? null : sound,
      () => gone.current,
    );
    busy.current = false;
    if (problem === null) close();
    else setFailure(problem);
  };
  const change = (next: Partial<LiveSound>) => {
    setFailure(null);
    setSound((old) => (old === null ? old : { ...old, ...next }));
  };

  const times = timeFields(info);
  // Lone values far from the others are left out of the suggested range. Someone who does not
  // see a chart learns it here.
  const range =
    sound === null
      ? null
      : (info.fields.find(({ name }) => name === sound.y)?.range ?? null);
  const below = range !== null && sound !== null && range[0] < sound.domain[0];
  const above = range !== null && sound !== null && range[1] > sound.domain[1];
  const ready = keep || sound !== null;
  const summary = [
    ...(keep || sound === null
      ? []
      : [
          sound.time === null
            ? t.format("ui-listen-plays-arriving", { field: sound.y })
            : t.format("ui-listen-plays", { field: sound.y, x: sound.time }),
          ...(range !== null && (below || above)
            ? [
                t.format("ui-listen-outside", {
                  side: below && above ? "both" : below ? "below" : "above",
                  low: { number: range[0] },
                  high: { number: range[1] },
                }),
              ]
            : []),
        ]),
    ...(replaces && !keep ? [t.format("ui-listen-replaces")] : []),
    t.format("ui-listen-saves"),
  ].join(" ");
  return (
    <form
      className={styles.form}
      onSubmit={(event) => {
        event.preventDefault();
        void start();
      }}
    >
      {canKeep && (
        <RadioGroup
          label={t.format("ui-listen-sound")}
          value={keep ? "keep" : "choose"}
          onChange={(value) => {
            setFailure(null);
            setKeep(value === "keep");
          }}
        >
          <Radio value="keep" description={t.format("ui-listen-keep-note")}>
            {t.format("ui-listen-keep")}
          </Radio>
          <Radio value="choose" description={t.format("ui-listen-choose-note")}>
            {t.format("ui-listen-choose")}
          </Radio>
        </RadioGroup>
      )}
      {!keep && sound !== null && (
        <>
          <FieldPickers
            values={heardFields(info).map(({ name }) => ({ name, unit: null }))}
            along={times.map(({ name }) => ({ name, unit: null }))}
            choice={{ value: sound.y, along: sound.time }}
            onChange={({ value, along }) => {
              change({
                y: value,
                time: along,
                // Another value has another range; the same one keeps what was typed.
                ...(value === sound.y
                  ? {}
                  : {
                      domain:
                        info.fields.find(({ name }) => name === value)
                          ?.domain ?? sound.domain,
                    }),
              });
            }}
            alongFor={(value) =>
              times.find(({ name }) => name !== value)?.name ?? null
            }
            text={{
              value: t.format("ui-listen-value"),
              valueHint: t.format("ui-quick-value-hint"),
              along: t.format("ui-listen-time"),
              alongHint: t.format("ui-listen-time-hint"),
              noField: t.format("ui-listen-as-it-arrives"),
            }}
          />
          <RadioGroup
            label={t.format("ui-listen-mark")}
            value={sound.mark}
            onChange={(value) => {
              change({ mark: value === "glide" ? "glide" : "tone" });
            }}
          >
            <Radio
              value="tone"
              description={t.format("ui-listen-mark-tone-note")}
            >
              {t.format("ui-listen-mark-tone")}
            </Radio>
            <Radio
              value="glide"
              description={t.format("ui-listen-mark-glide-note")}
            >
              {t.format("ui-listen-mark-glide")}
            </Radio>
          </RadioGroup>
          <NumberField
            label={t.format("ui-listen-low")}
            description={t.format("ui-listen-range-hint")}
            value={sound.domain[0]}
            formatOptions={{ maximumFractionDigits: 12 }}
            onChange={(low) => {
              change({ domain: [low, sound.domain[1]] });
            }}
          />
          <NumberField
            label={t.format("ui-listen-high")}
            description={t.format("ui-listen-range-hint")}
            value={sound.domain[1]}
            formatOptions={{ maximumFractionDigits: 12 }}
            onChange={(high) => {
              change({ domain: [sound.domain[0], high] });
            }}
          />
          <Switch
            isSelected={sound.events}
            description={t.format("ui-listen-events-hint")}
            onChange={(events) => {
              change({ events });
            }}
          >
            {t.format("ui-listen-events")}
          </Switch>
        </>
      )}
      {!(lost && !keep) && (
        <p id={note} className={styles.note}>
          {ready
            ? summary
            : t.format(silent ? "ui-listen-no-numbers" : "ui-listen-waiting", {
                name: streamName(t, stream),
              })}
        </p>
      )}
      {failure !== null && (
        <p role="alert" className={styles.failure}>
          {failure}
        </p>
      )}
      <DialogActions>
        <Button
          onPress={close}
          // While waiting the focus stays here, whatever comes.
          // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
          autoFocus={!startsReady}
          {...(ready || lost ? {} : { "aria-describedby": note })}
        >
          {t.format("ui-cancel")}
        </Button>
        {ready && (
          <Button
            type="submit"
            aria-describedby={note}
            // The fields hold the app core's suggestion, so the likely action comes first.
            // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
            autoFocus={startsReady}
          >
            {t.format("ui-stream-listen")}
          </Button>
        )}
      </DialogActions>
    </form>
  );
}
