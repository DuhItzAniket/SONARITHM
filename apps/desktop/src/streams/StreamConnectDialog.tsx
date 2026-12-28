// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client, StreamInfo, StreamOfferInfo } from "@sonarithm/ipc";
import {
  Button,
  DialogActions,
  ModalDialog,
  Option,
  Select,
  TextField,
} from "@sonarithm/ui";
import { useEffect, useRef, useState } from "react";

import { useLocalizer } from "../i18n.ts";

/** The stream sources of RFC-0001, in the order the dialog lists them. */
const TRANSPORTS = ["websocket", "osc", "serial", "mqtt", "tail"] as const;
type Transport = (typeof TRANSPORTS)[number];

/** Which field each source asks for. */
const FIELD: Readonly<Record<Transport, "url" | "port" | "path">> = {
  websocket: "url",
  osc: "port",
  serial: "port",
  mqtt: "url",
  tail: "path",
};

/**
 * Connect to a live stream (B06-T06; ADR-0012, A11Y-16). Two steps: the source and its
 * address, then the consent prompt, which shows what the app core will open
 * (`stream_offer` describes it without opening anything). Only the listener's Connect
 * sends `stream_connect` with the offer's token, so one approval opens one connection;
 * Cancel at either step opens nothing. A second press of Connect while the first is
 * answered is ignored. A file on another computer (`StreamOfferInfo.host`) gets its own
 * prompt, which says that host will be contacted (B06-T06 review).
 */
export function StreamConnectDialog({
  client,
  isOpen,
  onOpenChange,
  onConnected,
}: {
  readonly client: Client | null;
  readonly isOpen: boolean;
  readonly onOpenChange: (isOpen: boolean) => void;
  /** Gets the open streams after a connection. */
  readonly onConnected: (streams: readonly StreamInfo[]) => void;
}) {
  const t = useLocalizer();
  const [transport, setTransport] = useState<Transport>("websocket");
  const [address, setAddress] = useState("");
  const [topic, setTopic] = useState("");
  const [offer, setOffer] = useState<StreamOfferInfo | null>(null);
  // The consent step takes the form's place, so the field that had the focus is gone. Cancel
  // takes it at once, and again in the frame after if it was lost, once the focus scope around
  // both steps has settled (in WebKit an `autoFocus` here lost to it). A person who has pressed
  // Tab by then is on the next button, and stays there (F-342).
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (offer === null) return;
    const frame = requestAnimationFrame(() => {
      const button = cancel.current;
      const now = document.activeElement;
      const dialog = button?.closest("[data-modal-dialog]");
      if (now === dialog || dialog?.contains(now) !== true) button?.focus();
    });
    return () => {
      cancelAnimationFrame(frame);
    };
  }, [offer]);
  const [error, setError] = useState<string | null>(null);
  // Set while `stream_connect` is answered, so a double press sends the token once.
  const connecting = useRef(false);
  const field = FIELD[transport];
  const reset = () => {
    setOffer(null);
    setError(null);
  };
  // The dialog starts afresh when it opens, not when it closes: the first form would come
  // back while the prompt closes, take the focus and be read.
  const [wasOpen, setWasOpen] = useState(isOpen);
  if (isOpen !== wasOpen) {
    setWasOpen(isOpen);
    if (isOpen) reset();
  }
  const describe = () => {
    if (client === null || address.trim() === "") return;
    const value = address.trim();
    client
      .call({
        command: "stream_offer",
        args: {
          transport,
          url: field === "url" ? value : null,
          port: field === "port" ? value : null,
          topic:
            transport === "mqtt" && topic.trim() !== "" ? topic.trim() : null,
          path: field === "path" ? value : null,
        },
      })
      .then(
        (reply) => {
          setError(null);
          setOffer(reply);
        },
        (failure: unknown) => {
          setError(
            failure instanceof Error ? failure.message : String(failure),
          );
        },
      );
  };
  return (
    <ModalDialog
      title={t.format(
        offer === null ? "ui-stream-connect" : "ui-stream-consent-title",
      )}
      // The question is an alert dialog of its own: with the text only put in the form's
      // place, NVDA said "Cancel" and nothing of what would be opened (F-306).
      step={offer === null ? "source" : "question"}
      role={offer === null ? "dialog" : "alertdialog"}
      text={
        offer !== null && (
          <>
            <p>
              {offer.host === null
                ? t.format("ui-stream-consent", {
                    transport: offer.transport,
                    target: offer.target,
                  })
                : t.format("ui-stream-consent-network", {
                    target: offer.target,
                    host: offer.host,
                  })}
            </p>
            {offer.topic !== null && (
              <p>
                {t.format("ui-stream-consent-topic", { topic: offer.topic })}
              </p>
            )}
          </>
        )
      }
      isOpen={isOpen}
      onOpenChange={onOpenChange}
    >
      {(close) =>
        offer === null ? (
          <form
            onSubmit={(event) => {
              event.preventDefault();
              describe();
            }}
          >
            <Select
              label={t.format("ui-stream-transport")}
              // Focus starts on the first control (APG Dialog), or on the address when
              // connecting to it failed, so that the reason is read with it.
              // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
              autoFocus={error === null}
              value={transport}
              onChange={(key) => {
                if (key !== null) {
                  setTransport(key as Transport);
                  setError(null);
                }
              }}
            >
              {TRANSPORTS.map((id) => (
                <Option key={id} id={id}>
                  {t.format("ui-stream-transport-name", { transport: id })}
                </Option>
              ))}
            </Select>
            <TextField
              // The field's meaning changes with the source; remount it so its value and
              // validation start fresh.
              key={field}
              label={t.format(`ui-stream-${field}`)}
              description={t.format(`ui-stream-${field}-note`)}
              value={address}
              onChange={setAddress}
              isRequired
              // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
              autoFocus={error !== null}
              validationBehavior="aria"
              {...(error === null
                ? {}
                : { isInvalid: true, errorMessage: error })}
            />
            {transport === "mqtt" && (
              <TextField
                label={t.format("ui-stream-topic")}
                value={topic}
                onChange={setTopic}
              />
            )}
            <DialogActions>
              <Button onPress={close}>{t.format("ui-cancel")}</Button>
              <Button type="submit" isDisabled={address.trim() === ""}>
                {t.format("ui-stream-continue")}
              </Button>
            </DialogActions>
          </form>
        ) : (
          <DialogActions>
            {/* Cancel is the default (ADR-0012): Enter or Space on the prompt opens nothing. */}
            <Button
              ref={cancel}
              // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
              autoFocus
              onPress={close}
            >
              {t.format("ui-cancel")}
            </Button>
            <Button
              onPress={() => {
                if (client === null || connecting.current) return;
                connecting.current = true;
                client
                  .call({
                    command: "stream_connect",
                    args: { token: offer.token },
                  })
                  .then(
                    (reply) => {
                      setError(null);
                      onConnected(reply.streams);
                      close();
                    },
                    (failure: unknown) => {
                      setOffer(null);
                      setError(
                        failure instanceof Error
                          ? failure.message
                          : String(failure),
                      );
                    },
                  )
                  .finally(() => {
                    connecting.current = false;
                  });
              }}
            >
              {t.format("ui-stream-connect-action")}
            </Button>
          </DialogActions>
        )
      }
    </ModalDialog>
  );
}
