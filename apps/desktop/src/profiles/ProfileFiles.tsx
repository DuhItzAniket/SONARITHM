// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { Button } from "@sonarithm/ui";
import { open, save } from "@tauri-apps/plugin-dialog";

import { useLocalizer } from "../i18n.ts";
import { fileNameOf } from "./fileName.ts";
import styles from "./profiles.module.css";

/**
 * Import and Export of profiles through the system's dialogs (B05-T10; ADR-0033). The path
 * goes to the app core as it was chosen, which checks it; only the file's name is said
 * (rule 9). No ending is added to a typed name: the system asked about replacing the name
 * as typed, not another one, so a name without ".json" is refused instead.
 */
export function ProfileFiles({
  exports,
  isDisabled,
  onImport,
  onExport,
  onFailed,
}: {
  /** The name of the profile that Export writes; `null` when none is in use. */
  readonly exports: string | null;
  readonly isDisabled: boolean;
  readonly onImport: (path: string) => void;
  readonly onExport: (path: string) => void;
  /** The system's dialog did not open. */
  readonly onFailed: (cause: string) => void;
}) {
  const t = useLocalizer();
  const filters = [
    { name: t.format("ui-profile-files"), extensions: ["json"] },
  ];
  const failed = (error: unknown) => {
    onFailed(error instanceof Error ? error.message : String(error));
  };
  return (
    <div className={styles.row}>
      <Button
        isDisabled={isDisabled}
        onPress={() => {
          open({
            title: t.format("ui-profile-import-title"),
            multiple: false,
            directory: false,
            filters,
          }).then((path) => {
            // A cancelled dialog changes nothing.
            if (path !== null) onImport(path);
          }, failed);
        }}
      >
        {t.format("ui-profile-import")}
      </Button>
      {exports !== null && (
        <Button
          onPress={() => {
            save({
              title: t.format("ui-profile-export-title", { name: exports }),
              defaultPath: fileNameOf(exports),
              filters,
            }).then((path) => {
              if (path !== null) onExport(path);
            }, failed);
          }}
        >
          {t.format("ui-profile-export")}
        </Button>
      )}
    </div>
  );
}
