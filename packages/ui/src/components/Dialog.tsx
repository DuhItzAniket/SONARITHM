// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { ReactNode } from "react";
import { useEffect, useId, useRef } from "react";
import { setInteractionModality } from "react-aria";
// `react-aria` itself only sets the modality; it does not say which one it is.
import { getInteractionModality } from "react-aria/private/interactions/useFocusVisible";
import {
  Dialog as AriaDialog,
  DialogTrigger,
  Heading,
  Modal,
  ModalOverlay,
} from "react-aria-components";

import overlays from "./overlays.module.css";
import { cx } from "./cx.ts";

export { DialogTrigger };

/** Props for {@link ModalDialog}. */
export interface ModalDialogProps {
  /** The dialog's title, which names it. */
  readonly title: string;
  /** The content; a function receives `close`. */
  readonly children: ReactNode | ((close: () => void) => ReactNode);
  /** `alertdialog` for confirmations that interrupt (APG Alert Dialog). */
  readonly role?: "dialog" | "alertdialog";
  /**
   * What the dialog says before its controls: what a question is about, or why there is
   * nothing to choose. It shows under the title and describes the dialog, so a screen reader
   * reads it before the button that has the focus. Text left out of here, and tied to no
   * control, is not read (F-306).
   */
  readonly text?: ReactNode;
  /** Whether Escape and a click outside close it; on by default. */
  readonly isDismissable?: boolean;
  /** Open state when a command, not a trigger, opens it (the command palette). */
  readonly isOpen?: boolean;
  readonly onOpenChange?: (isOpen: boolean) => void;
  /**
   * Which step a dialog of several steps shows. Each step is another dialog to a screen
   * reader: it reads a title and a text only when the focus goes into an element where it
   * was not before (F-306).
   */
  readonly step?: string;
  /** What context help (F1) explains in it: `data-help`. Without it, dialogs in general. */
  readonly helpTopic?: string;
}

/**
 * A modal dialog (APG Dialog): focus moves inside and stays there, Escape closes it, and
 * focus returns to the control that opened it. Put it in a {@link DialogTrigger} after that
 * control, or control it with `isOpen` when a command opens it.
 *
 * `data-modal-dialog` tells it from the popovers of menus and lists, which React Aria gives
 * the dialog role too: context help opens over a dialog, never over those.
 */
export function ModalDialog({
  title,
  children,
  role = "dialog",
  text,
  isDismissable = true,
  isOpen,
  onOpenChange,
  step,
  helpTopic,
}: ModalDialogProps) {
  const textId = useId();
  const hasText = text !== undefined && text !== null && text !== false;
  return (
    <ModalOverlay
      className={cx(overlays.scrim)}
      isDismissable={isDismissable}
      {...(isOpen === undefined ? {} : { isOpen })}
      {...(onOpenChange === undefined ? {} : { onOpenChange })}
    >
      <Modal className={cx(overlays.modal)}>
        <AriaDialog
          key={step}
          role={role}
          {...(hasText ? { "aria-describedby": textId } : {})}
          className={cx(overlays.dialog)}
          data-modal-dialog=""
          data-help={helpTopic}
        >
          {({ close }) => (
            <>
              <FocusAtOnce />
              <Heading slot="title" className={cx(overlays.title)}>
                {title}
              </Heading>
              {hasText && (
                <div id={textId} className={cx(overlays.text)}>
                  {text}
                </div>
              )}
              {typeof children === "function" ? children(close) : children}
            </>
          )}
        </AriaDialog>
      </Modal>
    </ModalOverlay>
  );
}

/**
 * Gives the dialog around it the focus as it opens, unless something in it has it. React Aria
 * does that too, a moment later, and may then start a timer: after 500 ms it focuses the
 * dialog again if nothing has the focus. That is so for a moment while a second dialog closes
 * over this one, and the focus then went to this dialog instead of back to the control that
 * had opened the second (F-298). A child's effect runs before React Aria's, which finds the
 * focus here and starts no timer.
 *
 * The control in the dialog that takes the focus (`autoFocus`) takes it in the same step too.
 * React Aria (3.54.0) waits a frame, and for every CSS transition on the page, if it takes the
 * last input for a screen reader's: a press or a focus that came from no key and no mouse. Its
 * reason is VoiceOver on iOS. A shortcut with Ctrl or Cmd does not change that, so what a
 * person typed right after it went to the dialog itself and was lost (F-342). The app runs on
 * no phone, so the keyboard counts as in use. The effects of the controls run after this one,
 * which comes first in the dialog.
 */
function FocusAtOnce() {
  const mark = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (getInteractionModality() === "virtual") {
      setInteractionModality("keyboard");
    }
    const dialog = mark.current?.closest<HTMLElement>("[data-modal-dialog]");
    if (dialog?.contains(document.activeElement) === false) {
      dialog.focus({ preventScroll: true });
    }
  }, []);
  return <span ref={mark} hidden />;
}

/** The row of buttons at the end of a dialog; the default action goes last. */
export function DialogActions({ children }: { readonly children: ReactNode }) {
  return <div className={cx(overlays.actions)}>{children}</div>;
}
