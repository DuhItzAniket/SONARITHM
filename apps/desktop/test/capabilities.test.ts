// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The host's capabilities (09 §4, least privilege; ADR-0033 Confirmation): every capability
// file together grants exactly the host's IPC commands, the save dialog and the open dialog
// (ADR-0033's amendment, C01-T13), and nothing that reaches the file system, a shell, the
// network or another dialog. Adding a permission means
// changing this list, which ADR-0033 says needs an amendment first.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

const DIR = new URL("../src-tauri/capabilities/", import.meta.url);

/** The permissions the host may grant, and no other (ADR-0017 commands; ADR-0033 dialogs). */
const ALLOWED = [
  "allow-announce-native",
  "allow-close-window",
  "allow-ipc-binary",
  "allow-ipc-dispatch",
  "allow-ipc-subscribe",
  "allow-ipc-unsubscribe",
  "allow-smoke-report",
  "dialog:allow-open",
  "dialog:allow-save",
];

/** The dialogs, and only these: save (ADR-0033) and open for one file (its amendment). */
const DIALOGS = ["dialog:allow-open", "dialog:allow-save"];

interface Capability {
  readonly identifier: string;
  readonly windows?: readonly string[];
  /** Remote origins the capability would apply to; the host serves only its own UI. */
  readonly remote?: unknown;
  readonly permissions: readonly (string | { readonly identifier: string })[];
}

function capabilities(): Capability[] {
  return readdirSync(DIR)
    .filter((name) => name.endsWith(".json") || name.endsWith(".toml"))
    .map((name) => {
      assert.ok(name.endsWith(".json"), `${name}: capabilities are JSON here`);
      return JSON.parse(readFileSync(new URL(name, DIR), "utf8")) as Capability;
    });
}

const granted = () =>
  capabilities()
    .flatMap((c) => c.permissions)
    .map((p) => (typeof p === "string" ? p : p.identifier));

test("adr_0033 the capabilities grant exactly the IPC commands and the save and open dialogs", () => {
  assert.deepEqual([...new Set(granted())].sort(), ALLOWED);
});

test("adr_0033 no file system, shell, network, opener or other dialog permission", () => {
  const forbidden = granted().filter(
    (p) =>
      /^(fs|shell|http|opener|process|os|clipboard-manager|updater):/.test(p) ||
      (p.startsWith("dialog:") && !DIALOGS.includes(p)) ||
      p.endsWith(":default"),
  );
  assert.deepEqual(forbidden, []);
});

test("the capabilities apply to the main window only", () => {
  for (const capability of capabilities()) {
    assert.deepEqual(capability.windows, ["main"], capability.identifier);
  }
});

test("no capability reaches a remote URL", () => {
  // A `remote` block would hand these permissions to pages from another origin, which the
  // host never loads (it refuses navigation away from the bundled UI, 09 §4).
  for (const capability of capabilities()) {
    assert.equal(capability.remote, undefined, capability.identifier);
  }
});
