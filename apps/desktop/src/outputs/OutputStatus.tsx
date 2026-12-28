// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { Button } from "@sonarithm/ui";
import { useId, useRef } from "react";

import { useLocalizer } from "../i18n.ts";
import styles from "./outputs.module.css";
import type { Outputs } from "./useOutputs.ts";

/**
 * That notes go to another program, in the Status region for as long as an output is open
 * (ADR-0012: visible; C04-T09), with the button that ends it. It does not depend on the
 * sound: with sonification off the other program still gets the notes, and only this says so.
 * Where they go to is in the dialog alone.
 */
export function OutputStatus({
  outputs,
  listening,
}: {
  readonly outputs: Outputs;
  /** Whether a live stream is listened to, which is not sent. */
  readonly listening: boolean;
}) {
  const t = useLocalizer();
  const id = useId();
  const line = useRef<HTMLDivElement>(null);
  if (outputs.open.length === 0) return null;
  return (
    <div ref={line} className={styles.line} data-testid="output-status">
      <p id={id} className={styles.text}>
        {outputs.open
          .map(({ target, network }) =>
            t.format("ui-output-sending", {
              kind: target.kind,
              where: network ? "network" : "here",
            }),
          )
          .join(" ")}
        {listening && ` ${t.format("ui-output-not-live")}`}
      </p>
      <Button
        aria-describedby={id}
        onPress={() => {
          // The button goes away with the line, so the region takes the focus (KB-05).
          line.current?.closest<HTMLElement>("[data-region]")?.focus();
          outputs.stop(null);
        }}
      >
        {t.format("ui-output-stop")}
      </Button>
    </div>
  );
}
