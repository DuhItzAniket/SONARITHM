// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { displayChord } from "./chords.ts";
import type { CommandRegistry } from "./registry.ts";

/** The person's own key for command `id` as it is shown, or `null` when it has none. */
export function keyOf(registry: CommandRegistry, id: string): string | null {
  const chord = registry.bindings(id)[0];
  return chord === undefined ? null : displayChord(chord, registry.platform);
}
