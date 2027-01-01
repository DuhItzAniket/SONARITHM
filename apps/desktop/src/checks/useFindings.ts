// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client } from "@sonarithm/ipc";
import { IpcFailure } from "@sonarithm/ipc";
import { useEffect, useState } from "react";

import type { SpecSnapshot } from "../spec/store.ts";
import type { Findings } from "./model.ts";
import { findingsOf } from "./model.ts";

/** Nothing has compiled the spec yet (`lint_list`). */
const NOT_COMPILED = "SNR-APP-004";
/** The work on the fixes ended early, for something newer (`lint_fixes`). */
const ENDED = "SNR-APP-109";
/** How long the spec must rest before the fixes are asked for again. */
const QUIET_MS = 600;

export type FindingsState =
  | { readonly kind: "loading" }
  | { readonly kind: "notCompiled" }
  | { readonly kind: "failed"; readonly cause: string }
  | { readonly kind: "ready"; readonly findings: Findings };

/**
 * The last compile's findings, read again after each compile and each change of the spec.
 * The list comes at once and the fixes follow, since they take a compile each. When their
 * work is ended by an edit or a compile, that is no error for the person: they are asked for
 * again once it is quiet. While `held`, what is shown stays, so that a row does not change
 * under the one who has just pressed its button.
 */
export function useFindings(
  client: Client,
  snapshot: SpecSnapshot,
  held: boolean,
): FindingsState {
  const [state, setState] = useState<FindingsState>({ kind: "loading" });
  const [again, setAgain] = useState(0);
  const { compiles, revision, session } = snapshot;
  useEffect(() => {
    if (held) return;
    let live = true;
    let quiet: ReturnType<typeof setTimeout> | null = null;
    const show = (next: FindingsState) => {
      if (live) setState(next);
    };
    const later = () => {
      if (!live) return;
      quiet = setTimeout(() => {
        setAgain((count) => count + 1);
      }, QUIET_MS);
    };
    const read = async () => {
      const list = await client.call({ command: "lint_list" });
      const looking = findingsOf(list, null);
      // Without an edit to try there is nothing to wait for.
      if (!list.findings.some(({ fixable }) => fixable)) {
        show({ kind: "ready", findings: findingsOf(list, []) });
        return;
      }
      show({ kind: "ready", findings: looking });
      if (!live) return;
      try {
        const { fixes, generation } = await client.call({
          command: "lint_fixes",
        });
        if (generation === list.generation) {
          show({ kind: "ready", findings: findingsOf(list, fixes) });
        } else {
          later();
        }
      } catch (error) {
        if (error instanceof IpcFailure && error.code === ENDED) later();
        // Any other failure leaves the findings as they are, without a fix.
        else show({ kind: "ready", findings: findingsOf(list, []) });
      }
    };
    read().catch((error: unknown) => {
      show(
        error instanceof IpcFailure && error.code === NOT_COMPILED
          ? { kind: "notCompiled" }
          : {
              kind: "failed",
              cause: error instanceof Error ? error.message : String(error),
            },
      );
    });
    return () => {
      live = false;
      if (quiet !== null) clearTimeout(quiet);
    };
  }, [client, compiles, revision, session, held, again]);
  return state;
}
