// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { ModalDialog } from "@sonarithm/ui";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
// The palette composes React Aria's Autocomplete, SearchField and Menu directly: no
// @sonarithm/ui component wraps that pattern yet, and the palette is its only user
// (design-language §11, "Command palette").
import {
  Autocomplete,
  Input,
  Keyboard,
  Menu,
  MenuItem,
  SearchField,
  useFilter,
} from "react-aria-components";

import type { Announcer } from "../announcer/announcer.ts";
import { useLocalizer } from "../i18n.ts";
import { displayChord } from "./chords.ts";
import { useAvailableCommands, useCommands } from "./context.tsx";
import styles from "./commands.module.css";

/** A command chosen in the palette, run once the palette has gone. */
interface Chosen {
  id: string | null;
}

/**
 * Runs the chosen command as soon as the palette has gone, with the focus already back on
 * the element the palette was opened from, so the command decides where the focus goes
 * (keyboard §3). Nothing here waits:
 *
 * - React Aria restores the focus in the frame after the content unmounts, and only if it
 *   is still on the page's body. An opener in a collection (a tab, a table row) then takes
 *   it later still, in an effect of its own. A command run in between has its focus taken
 *   back, however long it waited.
 * - So this gives the focus back itself, in a microtask after the unmount: before any
 *   frame, and after the page behind the dialog is interactive again. React Aria then finds
 *   the focus off the body and leaves it alone.
 * - The opener takes the focus first, not only the command, so that a command that opens a
 *   dialog has an element to return it to, and one that moves nothing leaves it there.
 *
 * It must come before the search field, so its first layout effect sees the opener.
 */
function RunWhenGone({
  chosen,
  registry,
}: {
  readonly chosen: Chosen;
  /** The app's one command registry: stable, so the effect runs on unmount only. */
  readonly registry: { run(id: string): void };
}) {
  const opener = useRef<Element | null>(null);
  useLayoutEffect(() => {
    // Once: StrictMode runs this again in development, when the search field may already
    // have the focus.
    opener.current ??= document.activeElement;
  }, []);
  useEffect(
    () => () => {
      const id = chosen.id;
      chosen.id = null;
      if (id === null) return;
      const from = opener.current;
      queueMicrotask(() => {
        if (from instanceof HTMLElement && from.isConnected) {
          from.focus({ preventScroll: true });
        }
        registry.run(id);
      });
    },
    [chosen, registry],
  );
  return null;
}

/** Props for {@link CommandPalette}. */
export interface CommandPaletteProps {
  readonly isOpen: boolean;
  readonly onOpenChange: (isOpen: boolean) => void;
  readonly announcer: Announcer;
}

/**
 * The command palette (B02-T07, KB-01): every registered command with its current binding.
 * Typing filters the list while focus stays in the search field; arrows move through the
 * results (`aria-activedescendant`), Enter runs one. Each change of the result count is
 * announced ("3 commands"), so a screen-reader user knows what the filter left.
 */
export function CommandPalette({
  isOpen,
  onOpenChange,
  announcer,
}: CommandPaletteProps) {
  const t = useLocalizer();
  const registry = useCommands();
  const commands = useAvailableCommands();
  const { contains } = useFilter({ sensitivity: "base" });
  const [query, setQuery] = useState("");
  // The command to run once the palette's content has unmounted (RunWhenGone).
  const chosen = useRef<Chosen>({ id: null });
  // Autocomplete filters the menu itself (it keeps the active result in step); the same
  // test counts the matches for the announcement.
  const count = commands.filter(({ spec }) =>
    contains(t.format(spec.name), query),
  ).length;

  // Announce the count when the palette opens and whenever the filter changes it.
  useEffect(() => {
    if (isOpen) {
      announcer.announce({
        text: t.format("command-results", { count: { number: count } }),
        assertive: false,
        // One history entry while typing: the count last heard (keyboard §9.1).
        live: "palette-count",
      });
    }
  }, [isOpen, count, announcer, t]);

  const title = t.format("ui-command-palette");
  return (
    <ModalDialog
      title={title}
      isOpen={isOpen}
      helpTopic="palette"
      onOpenChange={(open) => {
        setQuery("");
        onOpenChange(open);
      }}
    >
      {(close) => (
        <Autocomplete
          inputValue={query}
          onInputChange={setQuery}
          filter={contains}
        >
          {/* First, so its layout effect sees the element the palette was opened from. */}
          <RunWhenGone chosen={chosen.current} registry={registry} />
          {/* The palette exists to be typed into; focus starts in its search field
              (APG combobox in a dialog). */}
          <SearchField
            aria-label={title}
            // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
            autoFocus
            className={styles.search ?? ""}
          >
            <Input className={styles.input ?? ""} />
          </SearchField>
          <Menu
            aria-label={title}
            items={commands}
            className={styles.results ?? ""}
            renderEmptyState={() => (
              <p className={styles.empty ?? ""}>
                {t.format("command-no-results")}
              </p>
            )}
            onAction={(id) => {
              // Run after the dialog has returned the focus, so the command decides where
              // the focus goes next (RunWhenGone).
              chosen.current.id = String(id);
              close();
              setQuery("");
            }}
          >
            {({ spec, bindings }) => {
              const name = t.format(spec.name);
              const binding = bindings[0];
              return (
                <MenuItem
                  id={spec.id}
                  textValue={name}
                  className={styles.item ?? ""}
                >
                  {name}
                  {binding !== undefined && (
                    // The binding is the item's description (aria-describedby). It is
                    // hidden from the name, which comes from the content, so the name is
                    // the command's name alone (WCAG 2.5.3).
                    <span aria-hidden="true">
                      <Keyboard className={styles.binding ?? ""}>
                        {displayChord(binding, registry.platform)}
                      </Keyboard>
                    </span>
                  )}
                </MenuItem>
              );
            }}
          </Menu>
        </Autocomplete>
      )}
    </ModalDialog>
  );
}
