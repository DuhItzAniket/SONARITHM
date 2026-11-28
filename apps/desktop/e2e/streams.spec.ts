// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Live streams in the UI (B06-T06; A11Y-16, ADR-0012; T-14): the consent prompt comes
// before any connection, and every stream control has a name and a state.
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";

const host = (page: Page) =>
  page.evaluateHandle(
    () => Reflect.get(window, "__SONARITHM_MOCK__") as { commands(): string[] },
  );

const commands = async (page: Page) =>
  (await host(page)).evaluate((mock) => mock.commands());

async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

/** Runs "Connect to a live stream…" from the command palette, by keyboard. */
async function openConnect(page: Page): Promise<void> {
  await page.keyboard.press(`${await primary(page)}+Shift+P`);
  await page.keyboard.type("Connect to a live stream");
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("dialog", { name: "Connect to a live stream" }),
  ).toBeVisible();
}

/** Fills the address and continues to the consent prompt. */
async function describe(page: Page, address: string): Promise<void> {
  const dialog = page.getByRole("dialog", { name: "Connect to a live stream" });
  await dialog.getByRole("textbox", { name: "Address" }).fill(address);
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("dialog", { name: "Connect to this source?" }),
  ).toBeVisible();
}

test.beforeEach(async ({ page }) => {
  await page.goto("/e2e.html");
  await expect(
    page.getByRole("main").getByText("No dataset is open."),
  ).toBeVisible();
});

test("adr_0012_the_consent_prompt_comes_before_any_connection", async ({
  page,
}) => {
  await openConnect(page);
  await describe(page, "ws://localhost:8080");
  const consent = page.getByRole("dialog", { name: "Connect to this source?" });
  await expect(consent).toContainText("ws://localhost:8080");
  await expect(consent).toContainText("nothing is sent from this computer");
  // Described, not opened: nothing connects until the listener chooses Connect.
  expect(await commands(page)).toContain("stream_offer");
  expect(await commands(page)).not.toContain("stream_connect");
  expect(await seriousViolations(page)).toEqual([]);
  // Cancel is the default focus, so Enter on the prompt opens nothing.
  await expect(consent.getByRole("button", { name: "Cancel" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(consent).toBeHidden();
  expect(await commands(page)).not.toContain("stream_connect");
});

test("adr_0012_a_file_is_named_alone_in_the_prompt", async ({ page }) => {
  await openConnect(page);
  const dialog = page.getByRole("dialog", { name: "Connect to a live stream" });
  await dialog.getByRole("button", { name: /Source/ }).focus();
  await page.keyboard.press("Enter");
  await page.getByRole("option", { name: "A file that grows" }).press("Enter");
  await dialog
    .getByRole("textbox", { name: "File to follow" })
    .fill("C:\\Users\\someone\\logs\\sensor.csv");
  await page.keyboard.press("Enter");
  const consent = page.getByRole("dialog", { name: "Connect to this source?" });
  await expect(consent).toContainText("the file sensor.csv");
  await expect(consent).not.toContainText("someone");
});

test("t_14_pause_hide_and_stop_a_live_stream_by_keyboard", async ({ page }) => {
  await openConnect(page);
  await describe(page, "ws://localhost:8080");
  // As a listener would: the prompt starts on Cancel, Tab reaches Connect.
  const consent = page.getByRole("dialog", { name: "Connect to this source?" });
  await expect(consent.getByRole("button", { name: "Cancel" })).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(consent.getByRole("button", { name: "Connect" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect.poll(() => commands(page)).toContain("stream_connect");
  // The Streams tab of the status region.
  const tab = page.getByRole("tab", { name: "Streams" });
  await tab.focus();
  await page.keyboard.press("Enter");
  const stream = page.getByRole("group", { name: /ws:\/\/localhost:8080/ });
  await expect(stream).toContainText("receiving, notices spoken");
  const pause = stream.getByRole("button", { name: "Pause" });
  const hide = stream.getByRole("button", { name: "Hide notices" });
  await expect(pause).toHaveAttribute("aria-pressed", "false");
  await expect(hide).toHaveAttribute("aria-pressed", "false");
  // Pause: data discarded and notices held (A11Y-16).
  await pause.focus();
  await page.keyboard.press("Space");
  await expect(pause).toHaveAttribute("aria-pressed", "true");
  await expect(stream).toContainText("paused, data discarded, notices waiting");
  // Hide notices too, then resume: still hidden, receiving again.
  await hide.focus();
  await page.keyboard.press("Space");
  await expect(hide).toHaveAttribute("aria-pressed", "true");
  await pause.focus();
  await page.keyboard.press("Space");
  await expect(pause).toHaveAttribute("aria-pressed", "false");
  await expect(hide).toHaveAttribute("aria-pressed", "true");
  await expect(stream).toContainText("receiving, notices logged only");
  expect(await seriousViolations(page)).toEqual([]);
  // Stop closes it.
  await stream.getByRole("button", { name: "Stop" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByText("No live stream is open.")).toBeVisible();
  const sent = await commands(page);
  for (const command of [
    "stream_pause",
    "stream_hide",
    "stream_resume",
    "stream_stop",
  ]) {
    expect(sent).toContain(command);
  }
});
