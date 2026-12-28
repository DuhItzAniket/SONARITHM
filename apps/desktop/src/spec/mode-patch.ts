// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { PatchOp } from "@sonarithm/ipc";

/** The modes, in the order the UI offers them (SDR-36; sound-design §2). */
export const MODES = ["analysis", "presentation", "monitoring"] as const;
export type SpecModeName = (typeof MODES)[number];

/** What goes with the mode: a scale, or other musical settings such as a tempo. */
export type MusicRemoved = "scale" | "settings";

/**
 * The patch that sets the mode of the spec `text`, or takes it away for the default
 * (analysis) with `null`. `music` is refused outside Presentation (SDR-10, `SNR-SPEC-040`),
 * so it goes in the same edit, and one Undo brings both back (F-341).
 */
export function modePatch(
  text: string | null,
  mode: SpecModeName | null,
): { readonly patch: PatchOp[]; readonly removed: MusicRemoved | null } {
  let spec: unknown = null;
  try {
    spec = JSON.parse(text ?? "null");
  } catch {
    // The app core refuses the edit of a text that is not JSON, and says why.
  }
  const has = (key: string) =>
    typeof spec === "object" && spec !== null && Object.hasOwn(spec, key);
  const patch: PatchOp[] =
    mode !== null
      ? [{ op: "add", path: "/mode", value: mode }]
      : has("mode")
        ? [{ op: "remove", path: "/mode" }]
        : [];
  if (mode === "presentation" || !has("music")) return { patch, removed: null };
  const music: unknown = Reflect.get(spec as object, "music");
  const scale =
    typeof music === "object" &&
    music !== null &&
    Object.hasOwn(music, "quantize");
  return {
    patch: [...patch, { op: "remove", path: "/music" }],
    removed: scale ? "scale" : "settings",
  };
}
