// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

/** A file name for `name`: what the systems' dialogs accept, without a folder. */
export function fileNameOf(name: string): string {
  const plain = name
    .replaceAll(/[\p{Cc}<>:"/\\|?*]+/gu, " ")
    .trim()
    .replaceAll(/\s+/g, "-")
    .replaceAll(/^\.+|\.+$/g, "");
  return `${plain === "" ? "profile" : plain}.json`;
}
