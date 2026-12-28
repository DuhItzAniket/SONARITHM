// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type {
  Client,
  LiveOutputInfo,
  LiveOutputKind,
  LiveOutputOfferInfo,
  LiveOutputTarget,
} from "@sonarithm/ipc";
import {
  Button,
  DialogActions,
  ModalDialog,
  Option,
  Select,
  TextField,
} from "@sonarithm/ui";
import { useEffect, useId, useRef, useState } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useLocalizer } from "../i18n.ts";
import styles from "./outputs.module.css";
import type { Outputs } from "./useOutputs.ts";

const message = (failure: unknown) =>
  failure instanceof Error ? failure.message : String(failure);

/** The MIDI ports of this computer, or why they are not known. */
interface Ports {
  readonly names: readonly string[];
  readonly problem: string | null;
}

/**
 * "Send to other programs…" (C04-T09; ADR-0012, ADR-0017 "Live output"): the notes of the
 * sound as MIDI to a port of this computer, or as OSC to an address.
 *
 * Nothing is opened without a person's choice. MIDI opens with the button beside the port
 * that was chosen. OSC has a second step, a question that names the address as the app core
 * understood it, and says "over the network" for every address that is not this computer;
 * only its "Start sending" opens the socket. The ports are looked for while this is open,
 * and nothing of it is remembered.
 */
export function SendDialog({
  client,
  announcer,
  outputs,
  silent,
  isOpen,
  onOpenChange,
}: {
  readonly client: Client | null;
  readonly announcer: Announcer;
  readonly outputs: Outputs;
  /** Whether there is no sound yet, so that a person agrees to send the next one's data. */
  readonly silent: boolean;
  readonly isOpen: boolean;
  readonly onOpenChange: (isOpen: boolean) => void;
}) {
  const t = useLocalizer();
  const [offer, setOffer] = useState<LiveOutputOfferInfo | null>(null);
  const [error, setError] = useState<string | null>(null);
  // Kept while the app runs, never beyond (ADR-0012): the question's Cancel and an address
  // that could not be opened lead back to it.
  const [address, setAddress] = useState("");
  // The question starts afresh when the dialog opens, not when it closes: the first step
  // would come back while the dialog goes, take the focus and be read.
  const [wasOpen, setWasOpen] = useState(isOpen);
  if (isOpen !== wasOpen) {
    setWasOpen(isOpen);
    if (isOpen) {
      setOffer(null);
      setError(null);
    }
  }
  /** Set while an output is being opened, so a double press sends its token once. */
  const opening = useRef(false);

  const openWith = async (token: number): Promise<void> => {
    if (client === null || opening.current) return;
    opening.current = true;
    try {
      const reply = await client.call({
        command: "live_output_open",
        args: { token },
      });
      outputs.set(reply.outputs);
    } finally {
      opening.current = false;
    }
  };
  const started = (kind: LiveOutputKind, close: () => void) => {
    close();
    announcer.announce({
      text: t.format("ui-output-started", { kind }),
      assertive: false,
    });
  };
  const describe = (target: LiveOutputTarget) =>
    client === null
      ? Promise.reject(new Error(t.format("ui-output-none")))
      : client.call({ command: "live_output_offer", args: { target } });

  return (
    <ModalDialog
      title={t.format(
        offer === null ? "ui-output-title" : "ui-output-question-title",
      )}
      step={offer === null ? "choose" : "question"}
      role={offer === null ? "dialog" : "alertdialog"}
      text={
        offer === null ? (
          <>
            <p>{t.format("ui-output-about")}</p>
            {/* HS-02 and HS-03 (sound-design §12): the limiter and the quiet first start keep
                only SONARITHM's own output safe. How loud the other program plays is its own. */}
            <p>{t.format("ui-output-volume")}</p>
          </>
        ) : (
          offer.target.kind === "osc" && (
            <>
              <p>
                {t.format("ui-output-question", {
                  where: offer.network ? "network" : "here",
                  target: offer.target.address,
                })}
              </p>
              {silent && <p>{t.format("ui-output-question-silent")}</p>}
            </>
          )
        )
      }
      isOpen={isOpen}
      onOpenChange={onOpenChange}
    >
      {(close) =>
        offer === null ? (
          <>
            <MidiSection
              client={client}
              sending={outputs.open.find((o) => o.target.kind === "midi")}
              onStop={() => {
                outputs.stop("midi");
              }}
              onStart={async (target) => {
                await openWith((await describe(target)).token);
                started("midi", close);
              }}
            />
            <OscSection
              sending={outputs.open.find((o) => o.target.kind === "osc")}
              error={error}
              address={address}
              onAddress={(value) => {
                setAddress(value);
                setError(null);
              }}
              onStop={() => {
                outputs.stop("osc");
              }}
              onContinue={() => {
                describe({ kind: "osc", address: address.trim() }).then(
                  (described) => {
                    setError(null);
                    setOffer(described);
                  },
                  (failure: unknown) => {
                    setError(message(failure));
                  },
                );
              }}
            />
            <DialogActions>
              <Button onPress={close}>{t.format("ui-close")}</Button>
            </DialogActions>
          </>
        ) : (
          <Question
            onCancel={close}
            onStart={() => {
              openWith(offer.token).then(
                () => {
                  started("osc", close);
                },
                (failure: unknown) => {
                  setOffer(null);
                  setError(message(failure));
                },
              );
            }}
          />
        )
      }
    </ModalDialog>
  );
}

/** The buttons of the question; Cancel is the default (ADR-0012). */
function Question({
  onCancel,
  onStart,
}: {
  readonly onCancel: () => void;
  readonly onStart: () => void;
}) {
  const t = useLocalizer();
  const cancel = useRef<HTMLButtonElement>(null);
  // As in "Connect to a live stream…": the question takes the place of the field that had the
  // focus. Cancel takes it again in the next frame if it was lost, and only then (F-342).
  useEffect(() => {
    const frame = requestAnimationFrame(() => {
      const button = cancel.current;
      const now = document.activeElement;
      const dialog = button?.closest("[data-modal-dialog]");
      if (now === dialog || dialog?.contains(now) !== true) button?.focus();
    });
    return () => {
      cancelAnimationFrame(frame);
    };
  }, []);
  return (
    <DialogActions>
      <Button
        ref={cancel}
        // eslint-disable-next-line jsx-a11y/no-autofocus -- Enter on the question opens nothing
        autoFocus
        onPress={onCancel}
      >
        {t.format("ui-cancel")}
      </Button>
      <Button onPress={onStart}>{t.format("ui-output-start")}</Button>
    </DialogActions>
  );
}

/** What is being sent, by its name or address, with its Stop. */
function Sending({
  output,
  onStop,
}: {
  readonly output: LiveOutputInfo;
  readonly onStop: () => void;
}) {
  const t = useLocalizer();
  const id = useId();
  const { target } = output;
  return (
    <div className={styles.row}>
      <p id={id} className={styles.text}>
        {t.format("ui-output-sending-to", {
          target: target.kind === "midi" ? target.name : target.address,
        })}
      </p>
      <Button aria-describedby={id} onPress={onStop}>
        {t.format("ui-output-stop-one", { kind: target.kind })}
      </Button>
    </div>
  );
}

/**
 * Keeps the focus in a section whose controls change. Stop goes away with what it stopped, and
 * a refusal belongs to a control that does not have the focus: `take` before such a change, and
 * the section's first control has it after (KB-05, WCAG 3.3.1).
 */
function useFocusIn(...changes: readonly unknown[]) {
  const section = useRef<HTMLElement>(null);
  const wanted = useRef(false);
  useEffect(() => {
    if (!wanted.current) return;
    wanted.current = false;
    section.current?.querySelector<HTMLElement>("input, button")?.focus();
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the changes to wait for
  }, changes);
  return {
    section,
    take: () => {
      wanted.current = true;
    },
  };
}

/** MIDI: the ports of this computer, looked for as the dialog opens and on request. */
function MidiSection({
  client,
  sending,
  onStart,
  onStop,
}: {
  readonly client: Client | null;
  readonly sending: LiveOutputInfo | undefined;
  readonly onStart: (target: LiveOutputTarget) => Promise<void>;
  readonly onStop: () => void;
}) {
  const t = useLocalizer();
  const heading = useId();
  const [ports, setPorts] = useState<Ports | null>(null);
  const [port, setPort] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const { section, take } = useFocusIn(sending, error);
  const look = () => {
    if (client === null) return;
    client.call({ command: "live_outputs", args: { ports: true } }).then(
      (reply) => {
        setPorts({
          names: reply.ports ?? [],
          problem: reply.portsError?.message ?? null,
        });
        setPort(0);
      },
      (failure: unknown) => {
        setPorts({ names: [], problem: message(failure) });
      },
    );
  };
  // Once as the dialog opens; the ports of this computer are asked for at no other time.
  const looked = useRef(false);
  useEffect(() => {
    if (looked.current) return;
    looked.current = true;
    look();
  });
  const name = ports?.names[port];
  return (
    <section ref={section} aria-labelledby={heading} className={styles.section}>
      <h3 id={heading} className={styles.heading}>
        {t.format("ui-output-midi")}
      </h3>
      {sending !== undefined ? (
        <Sending
          output={sending}
          onStop={() => {
            take();
            onStop();
          }}
        />
      ) : (
        <>
          {ports !== null && name === undefined && (
            <p className={styles.text}>
              {ports.problem ?? t.format("ui-output-no-ports")}
            </p>
          )}
          {name !== undefined && (
            <Select
              label={t.format("ui-output-port")}
              description={t.format("ui-output-port-note")}
              value={String(port)}
              onChange={(key) => {
                if (key !== null) setPort(Number(key));
                setError(null);
              }}
              {...(error === null
                ? {}
                : { isInvalid: true, errorMessage: error })}
            >
              {(ports?.names ?? []).map((each, index) => (
                // Two ports can have one name; their place tells them apart.
                <Option key={`${String(index)} ${each}`} id={String(index)}>
                  {each}
                </Option>
              ))}
            </Select>
          )}
          <div className={styles.row}>
            <Button
              onPress={() => {
                setError(null);
                look();
              }}
            >
              {t.format("ui-output-look")}
            </Button>
            {name !== undefined && (
              <Button
                onPress={() => {
                  onStart({ kind: "midi", port, name }).catch(
                    (failure: unknown) => {
                      take();
                      setError(message(failure));
                    },
                  );
                }}
              >
                {t.format("ui-output-start-midi")}
              </Button>
            )}
          </div>
        </>
      )}
    </section>
  );
}

/** OSC: an address without a default, then the question. */
function OscSection({
  sending,
  error,
  address,
  onAddress,
  onContinue,
  onStop,
}: {
  readonly sending: LiveOutputInfo | undefined;
  readonly error: string | null;
  readonly address: string;
  readonly onAddress: (value: string) => void;
  readonly onContinue: () => void;
  readonly onStop: () => void;
}) {
  const t = useLocalizer();
  const heading = useId();
  const { section, take } = useFocusIn(sending, error);
  return (
    <section ref={section} aria-labelledby={heading} className={styles.section}>
      <h3 id={heading} className={styles.heading}>
        {t.format("ui-output-osc")}
      </h3>
      {sending !== undefined ? (
        <Sending
          output={sending}
          onStop={() => {
            take();
            onStop();
          }}
        />
      ) : (
        <form
          className={styles.row}
          onSubmit={(event) => {
            event.preventDefault();
            if (address.trim() === "") return;
            // For a refusal, whose reason is read with the field.
            take();
            onContinue();
          }}
        >
          <TextField
            label={t.format("ui-output-address")}
            description={t.format("ui-output-address-note")}
            value={address}
            onChange={onAddress}
            autoComplete="off"
            // Back from the question because it could not be opened: the reason is read with it.
            // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
            autoFocus={error !== null}
            validationBehavior="aria"
            {...(error === null
              ? {}
              : { isInvalid: true, errorMessage: error })}
          />
          <Button type="submit" isDisabled={address.trim() === ""}>
            {t.format("ui-output-continue")}
          </Button>
        </form>
      )}
    </section>
  );
}
