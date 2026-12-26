// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { MenuButton, MenuItem, MenuSeparator, Submenu } from "@sonarithm/ui";

import { displayChord } from "../commands/chords.ts";
import { useAvailableCommands, useCommands } from "../commands/context.tsx";
import { useLocalizer } from "../i18n.ts";
import type { RecentEntry } from "./model.ts";

const OPENING = ["file.new", "file.open"] as const;
// Between opening and saving, as the work goes: a file that was opened is chosen from next.
const HEARING = ["data.quickSpec"] as const;
const SAVING = ["file.save", "file.saveAs"] as const;
const EXPORTING = ["file.export"] as const;

/**
 * The File menu, first in the top bar (B05-T09; KB-01, DL-P06): the file commands with
 * their current keys, the user's own included. Like the palette, it lists only commands
 * the app has registered, so no item does nothing.
 */
export function FileMenu({
  recent,
  onOpenRecent,
}: {
  /** The recent projects; `null` leaves the submenu out. */
  readonly recent: readonly RecentEntry[] | null;
  /** Opens a recent project by its position. */
  readonly onOpenRecent: (index: number) => void;
}) {
  const t = useLocalizer();
  const registry = useCommands();
  const commands = useAvailableCommands();

  const items = (ids: readonly string[]) =>
    commands
      .filter(({ spec }) => ids.includes(spec.id))
      .map(({ spec, bindings }) => {
        const binding = bindings[0];
        return (
          <MenuItem
            key={spec.id}
            id={spec.id}
            onAction={() => {
              registry.run(spec.id);
            }}
            {...(binding === undefined
              ? {}
              : { shortcut: displayChord(binding, registry.platform) })}
          >
            {t.format(spec.name)}
          </MenuItem>
        );
      });

  const hearing = items(HEARING);
  const saving = items(SAVING);
  const exporting = items(EXPORTING);
  return (
    <MenuButton label={t.format("ui-file-menu")}>
      {items(OPENING)}
      {recent !== null && (
        <Submenu label={t.format("ui-file-recent")}>
          {recent.length === 0 ? (
            <MenuItem id="none" isDisabled>
              {t.format("ui-file-recent-none")}
            </MenuItem>
          ) : (
            recent.map(({ index, label }) => (
              <MenuItem
                key={index}
                id={`recent-${String(index)}`}
                onAction={() => {
                  onOpenRecent(index);
                }}
              >
                {label}
              </MenuItem>
            ))
          )}
        </Submenu>
      )}
      {hearing.length > 0 && <MenuSeparator />}
      {hearing}
      {saving.length > 0 && <MenuSeparator />}
      {saving}
      {exporting.length > 0 && <MenuSeparator />}
      {exporting}
    </MenuButton>
  );
}
