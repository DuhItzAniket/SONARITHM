// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { useCallback, useEffect, useRef, useState } from "react";
import type { Key } from "react-aria-components";
import { GridList, GridListItem } from "react-aria-components";

import type { Severity } from "../icons/Severity.tsx";
import { SeverityIcon } from "../icons/Severity.tsx";
import { Button } from "./Button.tsx";
import { cx } from "./cx.ts";
import styles from "./findings.module.css";
import { ownScrollKeys } from "./scroll-keys.ts";

/** A button of a {@link FindingRow}. */
export interface FindingAction {
  readonly id: string;
  /** What it does, and to what: the button's text and name. */
  readonly label: string;
}

/**
 * The last line of a row, about its fix: a button, or words in its place. It keeps its
 * height, so a button that comes later moves nothing above it.
 */
export type FindingFix =
  | { readonly kind: "action"; readonly label: string }
  | { readonly kind: "text"; readonly text: string };

/** One row: every part already formatted by the caller (coding-standards §12.7). */
export interface FindingRow {
  readonly id: string;
  readonly severity: Severity;
  /** The severity in words, such as "Warning". */
  readonly severityLabel: string;
  /** What was found. */
  readonly message: string;
  /** More about it, one line each, such as where a value comes from. */
  readonly details: readonly string[];
  /** Buttons, reached with Right Arrow from the row. */
  readonly actions: readonly FindingAction[];
  /** About its fix; `null` for a finding that never has one. */
  readonly fix: FindingFix | null;
}

/** The action of the button in a row's {@link FindingFix}. */
export const FIX = "fix";

/** Props of {@link FindingList}. */
export interface FindingListProps {
  /** The ID of the heading that names the list. */
  readonly labelledBy: string;
  readonly rows: readonly FindingRow[];
  /** Shown when there are no rows. */
  readonly empty: string;
  /** Enter (or a click) on a row: go to its source. */
  readonly onActivate: (row: string) => void;
  /** One of the row's buttons: its action's ID, or {@link FIX}. */
  readonly onAction: (row: string, action: string) => void;
}

/**
 * Findings with what can be done about each (C05-T11; keyboard §5.10): a React Aria grid
 * list, one Tab stop. The arrows, Home and End move through the rows, Enter goes to the
 * source, and Right Arrow goes to a row's buttons.
 *
 * What a row says about its fix can change while somebody is on it. The name that a screen
 * reader has for the row then stays as it is until the focus leaves the row: NVDA reads a
 * changed name of the focused element aloud, although nothing was asked.
 */
export function FindingList({
  labelledBy,
  rows,
  empty,
  onActivate,
  onAction,
}: FindingListProps) {
  return (
    <GridList
      ref={ownScrollKeys}
      aria-labelledby={labelledBy}
      className={cx(styles.list)}
      items={rows}
      // The buttons call the newest `onAction`, also in a row that has not changed.
      dependencies={[onAction]}
      renderEmptyState={() => <p className={cx(styles.empty)}>{empty}</p>}
      onAction={(key: Key) => {
        onActivate(String(key));
      }}
    >
      {(row) => <Row row={row} onAction={onAction} />}
    </GridList>
  );
}

function Row({
  row,
  onAction,
}: {
  readonly row: FindingRow;
  readonly onAction: (row: string, action: string) => void;
}) {
  const { fix } = row;
  const said =
    fix === null ? [] : [fix.kind === "action" ? fix.label : fix.text];
  const [name, hold] = useHeldName(
    [`${row.severityLabel}. ${row.message}`, ...row.details, ...said].join(" "),
  );
  return (
    <GridListItem
      ref={hold}
      id={row.id}
      textValue={name}
      className={cx(styles.row)}
    >
      <span className={cx(styles.severity)} data-severity={row.severity}>
        <SeverityIcon severity={row.severity} />
        {row.severityLabel}
      </span>
      <div className={cx(styles.text)}>
        <span>{row.message}</span>
        {row.details.map((detail) => (
          <span key={detail} className={cx(styles.detail)}>
            {detail}
          </span>
        ))}
      </div>
      <div className={cx(styles.actions)}>
        {row.actions.map(({ id, label }) => (
          <Button
            key={id}
            onPress={() => {
              onAction(row.id, id);
            }}
          >
            {label}
          </Button>
        ))}
      </div>
      {fix !== null && (
        <div className={cx(styles.fix)}>
          {fix.kind === "action" ? (
            <Button
              onPress={() => {
                onAction(row.id, FIX);
              }}
            >
              {fix.label}
            </Button>
          ) : (
            <span className={cx(styles.detail)}>{fix.text}</span>
          )}
        </div>
      )}
    </GridListItem>
  );
}

/**
 * `name`, kept as it was while the focus is on or in the element the returned ref is given
 * to; the newest one afterwards.
 */
function useHeldName(
  name: string,
): readonly [string, (element: HTMLElement | null) => void] {
  const [held, setHeld] = useState(name);
  const newest = useRef(name);
  const element = useRef<HTMLElement | null>(null);
  const left = useCallback((event: FocusEvent) => {
    const row = event.currentTarget;
    const to = event.relatedTarget;
    // Between the row and its buttons the focus stays in the row.
    if (row instanceof Node && to instanceof Node && row.contains(to)) return;
    setHeld(newest.current);
  }, []);
  const ref = useCallback(
    (next: HTMLElement | null) => {
      element.current?.removeEventListener("focusout", left);
      element.current = next;
      next?.addEventListener("focusout", left);
    },
    [left],
  );
  useEffect(() => {
    newest.current = name;
    if (element.current?.contains(document.activeElement) !== true) {
      setHeld(name);
    }
  }, [name]);
  return [held, ref];
}
