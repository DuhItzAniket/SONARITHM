// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";
import type { Client, PatchOp } from "@sonarithm/ipc";
import { DESIGN_RULES, IpcFailure } from "@sonarithm/ipc";
import {
  Button,
  DialogActions,
  ModalDialog,
  Switch,
  TextField,
} from "@sonarithm/ui";
import type { FindingFix, FindingRow } from "@sonarithm/ui/finding-list";
import { FindingList, FIX } from "@sonarithm/ui/finding-list";
import type { RefObject } from "react";
import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";

import type { RoutedAnnouncer } from "../announcer/announcer.ts";
import { useLocalizer } from "../i18n.ts";
import { focusAfterDialog, focusIfLost } from "../project/focus.ts";
import type { SpecContextValue } from "../spec/context.ts";
import { useSpecContext, useSpecSnapshot } from "../spec/context.ts";
import { goToDiagnostic } from "../spec/go-to.ts";
import { place, severityLabel, severityOf } from "../spec/place.ts";
import { applySpeech, messageOf } from "../spec/speech.ts";
import styles from "./checks.module.css";
import type { Finding, Fix } from "./model.ts";
import {
  experimentalPatch,
  raisesVersion,
  suppressPatch,
  trackAt,
} from "./model.ts";
import { useFindings } from "./useFindings.ts";

/** What a row's button does, besides its fix. */
const ABOUT = "about ";
const TURN_OFF = "turnOff";

/** The finding a dialog is about. */
type Asking =
  | { readonly kind: "rule"; readonly rule: string }
  | {
      readonly kind: "turnOff";
      readonly rule: string;
      readonly track: string | null;
    };

interface PanelProps {
  readonly client: Client;
  readonly announcer: RoutedAnnouncer;
  readonly showSpec: () => void;
  /** The first heading, which takes the focus from "Go to the checks". */
  readonly headingRef: RefObject<HTMLHeadingElement | null>;
}

/**
 * The Status region's Checks tab (C05-T11; keyboard-and-navigation §5.10): what the
 * perceptual lint found in the last compile, and what can be done about each finding. Every
 * change is one undoable edit, compiled at once and said once. Loaded with the tab, since it
 * brings the texts of the design rules and places findings in the spec.
 */
export default function ChecksPanel(props: PanelProps) {
  const context = useSpecContext();
  return context === null ? null : <Findings {...props} context={context} />;
}

function Findings({
  client,
  announcer,
  showSpec,
  headingRef,
  context,
}: PanelProps & { readonly context: SpecContextValue }) {
  const t = useLocalizer();
  const heading = useId();
  const { store, bridge } = context;
  const snapshot = useSpecSnapshot(store);
  const [working, setWorking] = useState(false);
  const [asking, setAsking] = useState<Asking | null>(null);
  const state = useFindings(client, snapshot, working);
  const list = state.kind === "ready" ? state.findings.list : [];
  const [around, findRow] = useRowFocus(headingRef);
  // The button that opened a dialog, by its words: they stay when React draws it again.
  const opener = useRef("");
  const closeDialog = () => {
    setAsking(null);
    focusAfterDialog(() => {
      const row = findRow();
      const buttons = row?.querySelectorAll("button") ?? [];
      return (
        [...buttons].find((one) => one.textContent === opener.current) ?? row
      );
    });
  };

  const say = (text: string, assertive = false) => {
    announcer.announce({ text, assertive });
  };
  /** Compiles, and says `done` with what came of it. */
  const check = async (done: string | null) => {
    const outcome = await store.compileAgain();
    if (outcome === null) return;
    const result = applySpeech(
      t,
      outcome.kind === "compiled"
        ? { kind: "applied", report: outcome.report }
        : { kind: "appliedNotCompiled", error: outcome.error },
    );
    say(done === null ? result : `${done} ${result}`);
  };
  /** Runs one action at a time; the list changes only when it has ended. */
  const work = (action: () => Promise<void>) => {
    if (working) return;
    setWorking(true);
    action()
      .catch((error: unknown) => {
        const cause =
          error instanceof IpcFailure ? error.message : String(error);
        say(t.format("ui-checks-refused", { cause }), true);
      })
      .finally(() => {
        setWorking(false);
      });
  };
  const edit = (
    patch: readonly PatchOp[],
    label: string,
    done: string,
    generation?: number,
  ) => {
    work(async () => {
      await store.patch(patch, label, generation);
      await check(done);
    });
  };

  const goTo = (id: string) => {
    const finding = list.find((one) => one.id === id);
    if (finding === undefined) return;
    // In the text of the editor, which can have edits that are not applied.
    const text = bridge.draft() ?? snapshot.text ?? "";
    const counts = { errors: 0, warnings: 0, info: 0 };
    const diagnostics = [finding.info.diagnostic];
    const [target] = place({ text, diagnostics, counts });
    if (target === undefined) return;
    goToDiagnostic(t, context, announcer, showSpec, target);
  };
  const act = (id: string, action: string) => {
    const finding = list.find((one) => one.id === id);
    if (finding === undefined || state.kind !== "ready") return;
    const { info, fix } = finding;
    opener.current = document.activeElement?.textContent ?? "";
    if (action === FIX) {
      if (fix.kind !== "edit") return;
      const what = fix.edit.label;
      edit(
        fix.edit.patch,
        t.format("ui-checks-fix", { what }),
        t.format("ui-checks-fixed", { what }),
        state.findings.generation,
      );
    } else if (action === TURN_OFF) {
      if (info.rule === null) return;
      const track = trackAt(snapshot.text, info.diagnostic.pointer);
      setAsking({ kind: "turnOff", rule: info.rule, track });
    } else if (action.startsWith(ABOUT)) {
      setAsking({ kind: "rule", rule: action.slice(ABOUT.length) });
    }
  };

  /** `text`, and that the edit it is about raises the spec's version, when it does. */
  const withVersion = (text: string) =>
    raisesVersion(snapshot.text)
      ? `${text} ${t.format("ui-checks-raises-version")}`
      : text;
  const stale =
    snapshot.compiledText !== null && snapshot.compiledText !== snapshot.text;
  return (
    <section aria-labelledby={heading} className={styles.checks}>
      <h3
        id={heading}
        ref={headingRef}
        tabIndex={-1}
        className={styles.heading}
      >
        {t.format("ui-checks-findings")}
      </h3>
      {snapshot.text !== null && (stale || state.kind === "notCompiled") && (
        <div className={styles.line}>
          <p className={styles.text}>
            {t.format(stale ? "ui-checks-stale" : "ui-checks-not-compiled")}
          </p>
          <Button
            onPress={() => {
              // The button goes with what it said.
              work(() =>
                check(null).then(() => {
                  focusIfLost(findRow);
                }),
              );
            }}
          >
            {t.format("ui-checks-check-now")}
          </Button>
        </div>
      )}
      <div ref={around}>
        <FindingList
          labelledBy={heading}
          rows={list.map((finding) => rowOf(t, snapshot.text, finding))}
          empty={
            snapshot.text === null
              ? t.format("ui-checks-no-spec")
              : state.kind === "failed"
                ? t.format("ui-checks-failed", { cause: state.cause })
                : t.format("ui-checks-none", { state: state.kind })
          }
          onActivate={goTo}
          onAction={act}
        />
      </div>
      {state.kind === "ready" && (
        <Switch
          isSelected={state.findings.experimental}
          description={withVersion(t.format("ui-checks-experimental-about"))}
          onChange={(on) => {
            const name = t.format("ui-checks-experimental");
            edit(
              experimentalPatch(snapshot.text, on),
              t.format("ui-edit-set", { name }),
              t.format("ui-checks-experimental-set", {
                on: on ? "yes" : "no",
              }),
            );
          }}
        >
          {t.format("ui-checks-experimental")}
        </Switch>
      )}
      <RuleDialog
        rule={asking?.kind === "rule" ? asking.rule : null}
        onClose={closeDialog}
      />
      <TurnOffDialog
        asking={asking?.kind === "turnOff" ? asking : null}
        about={withVersion(t.format("ui-checks-reason-about"))}
        onClose={closeDialog}
        onTurnOff={({ rule, track }, reason) => {
          setAsking(null);
          const kind = track === null ? "spec" : "track";
          const where = { rules: rule, kind, track: track ?? "" };
          // Its button goes with the finding.
          focusAfterDialog(findRow);
          edit(
            suppressPatch(snapshot.text, rule, track, reason),
            t.format("ui-checks-turn-off-edit", where),
            t.format("ui-checks-turned-off", where),
          );
        }}
      />
    </section>
  );
}

/** A finding as a row of the list. */
function rowOf(
  t: Localizer,
  text: string | null,
  { id, info, fix }: Finding,
): FindingRow {
  const { diagnostic, rule, note } = info;
  const track = trackAt(text, diagnostic.pointer);
  return {
    id,
    severity: severityOf(diagnostic),
    severityLabel: severityLabel(t, severityOf(diagnostic)),
    message: messageOf(t, diagnostic),
    details: note === null ? [] : [note],
    actions: [
      ...diagnostic.rules
        .filter((one) => DESIGN_RULES[one] !== undefined)
        .map((one) => ({
          id: `${ABOUT}${one}`,
          label: t.format("ui-checks-about-rule", { rules: one }),
        })),
      ...(rule === null
        ? []
        : [
            {
              id: TURN_OFF,
              label: t.format("ui-checks-turn-off", {
                rules: rule,
                kind: track === null ? "spec" : "track",
                track: track ?? "",
              }),
            },
          ]),
    ],
    fix: fixOf(t, fix),
  };
}

function fixOf(t: Localizer, fix: Fix): FindingFix | null {
  switch (fix.kind) {
    case "never":
      return null;
    case "looking":
    case "none":
      return {
        kind: "text",
        text: t.format("ui-checks-fix-state", { state: fix.kind }),
      };
    case "edit":
      return {
        kind: "action",
        label: t.format("ui-checks-fix", { what: fix.edit.label }),
      };
  }
}

/**
 * Keeps the focus in the list when what had it goes away: a finding that is fixed, or a
 * button that is worked out again. It goes to the finding's row, else to the row that has
 * taken its place, else to the last one, else to the heading (KB-05). Returns the ref of the
 * element around the list, and what finds the row.
 */
function useRowFocus(
  heading: RefObject<HTMLHeadingElement | null>,
): readonly [RefObject<HTMLDivElement | null>, () => HTMLElement | null] {
  const around = useRef<HTMLDivElement>(null);
  const last = useRef<{
    /** What had the focus: only when it is gone is the focus lost. */
    readonly element: Element;
    readonly id: string;
    readonly at: number;
  } | null>(null);
  const rowsNow = () => [
    // Without a key it is the row that says that the list is empty.
    ...(around.current?.querySelectorAll<HTMLElement>(
      '[role="row"][data-key]',
    ) ?? []),
  ];
  const find = (): HTMLElement | null => {
    const rows = rowsNow();
    const was = last.current;
    const same = rows.find((row) => row.dataset.key === was?.id);
    const next = rows[Math.min(was?.at ?? 0, rows.length - 1)];
    return same ?? next ?? heading.current;
  };
  useEffect(() => {
    const box = around.current;
    if (box === null) return;
    const came = ({ target }: FocusEvent) => {
      if (!(target instanceof Element)) return;
      const row = target.closest<HTMLElement>('[role="row"]');
      const id = row?.dataset.key;
      if (row == null || id === undefined) return;
      last.current = { element: target, id, at: rowsNow().indexOf(row) };
    };
    const left = ({ target, relatedTarget: to }: FocusEvent) => {
      const inside =
        to instanceof Element &&
        (box.contains(to) || to.closest("[data-modal-dialog]") !== null);
      // The focus left by itself, and not because its element went away.
      if (!inside && target instanceof Element && target.isConnected) {
        last.current = null;
      }
    };
    box.addEventListener("focusin", came);
    box.addEventListener("focusout", left);
    return () => {
      box.removeEventListener("focusin", came);
      box.removeEventListener("focusout", left);
    };
  }, []);
  useLayoutEffect(() => {
    if (last.current === null) return;
    // React Aria draws its rows after this component, so what had the focus goes only then.
    // A dialog that closes gives the focus back itself, to a button that is still there.
    const frame = requestAnimationFrame(() => {
      if (
        last.current?.element.isConnected === false &&
        document.activeElement === document.body
      ) {
        find()?.focus();
      }
    });
    return () => {
      cancelAnimationFrame(frame);
    };
  });
  return [around, find];
}

/** What a design rule says, how binding it is, and what it rests on; only read. */
function RuleDialog({
  rule,
  onClose,
}: {
  readonly rule: string | null;
  readonly onClose: () => void;
}) {
  const t = useLocalizer();
  // The last one stays while the dialog closes.
  const [shown, setShown] = useState(rule);
  if (rule !== null && rule !== shown) setShown(rule);
  const text = shown === null ? undefined : DESIGN_RULES[shown];
  return (
    <ModalDialog
      isOpen={rule !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
      title={t.format("ui-checks-rule-title", { rules: shown ?? "" })}
      text={
        text !== undefined && (
          <>
            <p className={styles.text}>
              {t.format("ui-checks-rule-strength", {
                kind: text.strength,
              })}
            </p>
            {/* The catalogue of the rules is in English only. */}
            <p lang="en" className={styles.text}>
              {text.text}
            </p>
            <p className={styles.text}>
              {t.format("ui-checks-rule-evidence")}{" "}
              <span lang="en">{text.evidence}</span>
            </p>
          </>
        )
      }
    >
      <DialogActions>
        {/* The one control of the dialog. */}
        {/* eslint-disable-next-line jsx-a11y/no-autofocus -- see above */}
        <Button autoFocus onPress={onClose}>
          {t.format("ui-close")}
        </Button>
      </DialogActions>
    </ModalDialog>
  );
}

type TurnOff = Extract<Asking, { kind: "turnOff" }>;

/** Asks why a rule is turned off: the spec keeps the reason (RFC-0004 §4). */
function TurnOffDialog({
  asking,
  about,
  onClose,
  onTurnOff,
}: {
  readonly asking: TurnOff | null;
  /** What becomes of the reason, and of the spec. */
  readonly about: string;
  readonly onClose: () => void;
  readonly onTurnOff: (what: TurnOff, reason: string) => void;
}) {
  const t = useLocalizer();
  const [shown, setShown] = useState(asking);
  if (asking !== null && asking !== shown) setShown(asking);
  return (
    <ModalDialog
      isOpen={asking !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
      title={t.format("ui-checks-turn-off-title", {
        rules: shown?.rule ?? "",
        kind: shown?.track == null ? "spec" : "track",
        track: shown?.track ?? "",
      })}
    >
      {(close) =>
        shown !== null && (
          <TurnOffForm
            about={about}
            close={close}
            onReason={(reason) => {
              onTurnOff(shown, reason);
            }}
          />
        )
      }
    </ModalDialog>
  );
}

function TurnOffForm({
  about,
  close,
  onReason,
}: {
  readonly about: string;
  readonly close: () => void;
  readonly onReason: (reason: string) => void;
}) {
  const t = useLocalizer();
  const [reason, setReason] = useState("");
  const [missing, setMissing] = useState(false);
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        const why = reason.trim();
        setMissing(why === "");
        if (why !== "") onReason(why);
      }}
    >
      <TextField
        label={t.format("ui-checks-reason")}
        description={about}
        // The dialog exists to be typed into; focus starts in its field (APG Dialog).
        // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
        autoFocus
        value={reason}
        onChange={(next) => {
          setReason(next);
          setMissing(false);
        }}
        validationBehavior="aria"
        {...(missing
          ? {
              isInvalid: true,
              errorMessage: t.format("ui-checks-reason-missing"),
            }
          : {})}
      />
      <DialogActions>
        <Button onPress={close}>{t.format("ui-cancel")}</Button>
        <Button type="submit">{t.format("ui-checks-turn-off-action")}</Button>
      </DialogActions>
    </form>
  );
}
