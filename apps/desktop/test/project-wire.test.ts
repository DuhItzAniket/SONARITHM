// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

test("b05_t09 the hand-written protocol part goes once codegen has it", () => {
  const generated = readFileSync(
    new URL("../../../packages/ipc/src/generated/protocol.ts", import.meta.url),
    "utf8",
  );
  assert.ok(
    !generated.includes("project_get"),
    "protocol.ts has the project commands now: delete src/project/wire.ts and this test, and import the types from @sonarithm/ipc.",
  );
});
