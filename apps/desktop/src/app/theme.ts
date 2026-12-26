// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Settings } from "@sonarithm/ipc";

/**
 * Shows the app in `theme`, the `theme` setting (design-language §5.4): the token styles read
 * it from the root element. With `system` the operating system decides, and forced colours
 * (a Windows contrast theme) win over every theme, in the styles themselves.
 */
export function showTheme(theme: Settings["theme"]): void {
  document.documentElement.dataset.theme = theme;
}
