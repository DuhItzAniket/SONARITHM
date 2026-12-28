// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Live streams in the UI (B06-T06; A11Y-16, ADR-0012; T-14): the consent prompt comes
// before any connection, and every stream control has a name and a state.
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";
import { runCommand } from "./command-palette.ts";
import { holdFrames } from "./frames.ts";

const host = (page: Page) =>
  page.evaluateHandle(
    () => Reflect.get(window, "__SONARITHM_MOCK__") as { commands(): string[] },
  );

const commands = async (page: Page) =>
  (await host(page)).evaluate((mock) => mock.commands());

/** Runs "Connect to a live stream…" from the command palette, by keyboard. */
async function openConnect(page: Page): Promise<void> {
  await runCommand(page, "Connect to a live stream");
  await expect(
    page.getByRole("dialog", { name: "Connect to a live stream" }),
  ).toBeVisible();
}

/** After a connection the new stream's "Listen live" has the focus. */
const expectReady = (page: Page, name: string) =>
  expect(
    page
      .getByRole("group", { name, exact: true })
      .getByRole("button", { name: "Listen live" }),
  ).toBeFocused();

/** Fills the address and continues to the consent prompt. */
async function describe(page: Page, address: string): Promise<void> {
  const dialog = page.getByRole("dialog", { name: "Connect to a live stream" });
  await dialog.getByRole("textbox", { name: "Address" }).fill(address);
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("alertdialog", { name: "Connect to this source?" }),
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
  const consent = page.getByRole("alertdialog", {
    name: "Connect to this source?",
  });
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
  const path = dialog.getByRole("textbox", { name: "File to follow" });
  // What is read of the file is said before the user approves anything.
  await expect(path).toHaveAccessibleDescription(
    /Only new lines are played\. The start of the file is read too/,
  );
  await path.fill("C:\\Users\\someone\\logs\\sensor.csv");
  await page.keyboard.press("Enter");
  const consent = page.getByRole("alertdialog", {
    name: "Connect to this source?",
  });
  await expect(consent).toContainText("the file sensor.csv");
  await expect(consent).not.toContainText("someone");
});

test("adr_0012_a_network_file_names_the_computer_it_contacts", async ({
  page,
}) => {
  await openConnect(page);
  const dialog = page.getByRole("dialog", { name: "Connect to a live stream" });
  await dialog.getByRole("button", { name: /Source/ }).focus();
  await page.keyboard.press("Enter");
  await page.getByRole("option", { name: "A file that grows" }).press("Enter");
  await dialog
    .getByRole("textbox", { name: "File to follow" })
    .fill("\\\\203.0.113.5\\share\\log.csv");
  await page.keyboard.press("Enter");
  const consent = page.getByRole("alertdialog", {
    name: "Connect to this source?",
  });
  await expect(consent).toContainText(
    "from another computer, 203.0.113.5, over the network",
  );
  await expect(consent).not.toContainText("nothing is sent");
  expect(await commands(page)).not.toContain("stream_connect");
});

test("f_342_tab_as_the_question_opens_goes_to_connect_and_stays_there", async ({
  page,
}) => {
  await openConnect(page);
  const release = await holdFrames(page);
  await describe(page, "ws://localhost:8080");
  const question = page.getByRole("alertdialog", {
    name: "Connect to this source?",
  });
  await expect(question.getByRole("button", { name: "Cancel" })).toBeFocused();
  await page.keyboard.press("Tab");
  const connect = question.getByRole("button", { name: "Connect" });
  await expect(connect).toBeFocused();
  // Cancel, which takes the focus again if it was lost, leaves it there.
  await release();
  await expect(connect).toBeFocused();
});

test("t_14_pause_hide_and_stop_a_live_stream_by_keyboard", async ({ page }) => {
  await openConnect(page);
  await describe(page, "ws://localhost:8080");
  // As a listener would: the prompt starts on Cancel, Tab reaches Connect.
  const consent = page.getByRole("alertdialog", {
    name: "Connect to this source?",
  });
  await expect(consent.getByRole("button", { name: "Cancel" })).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(consent.getByRole("button", { name: "Connect" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect.poll(() => commands(page)).toContain("stream_connect");
  await expectReady(page, "ws://localhost:8080");
  // The Streams tab of the status region.
  const tab = page.getByRole("tab", { name: "Streams" });
  await tab.focus();
  await page.keyboard.press("Enter");
  const stream = page.getByRole("group", { name: /ws:\/\/localhost:8080/ });
  await expect(stream).toContainText("Receiving, notices spoken");
  const pause = stream.getByRole("button", { name: "Pause" });
  const hide = stream.getByRole("button", { name: "Hide notices" });
  await expect(pause).toHaveAttribute("aria-pressed", "false");
  await expect(hide).toHaveAttribute("aria-pressed", "false");
  // Pause: data discarded and notices held (A11Y-16).
  await pause.focus();
  await page.keyboard.press("Space");
  await expect(pause).toHaveAttribute("aria-pressed", "true");
  await expect(stream).toContainText("Paused, data discarded, notices waiting");
  // Hide notices too, then resume: still hidden, receiving again.
  await hide.focus();
  await page.keyboard.press("Space");
  await expect(hide).toHaveAttribute("aria-pressed", "true");
  await pause.focus();
  await page.keyboard.press("Space");
  await expect(pause).toHaveAttribute("aria-pressed", "false");
  await expect(hide).toHaveAttribute("aria-pressed", "true");
  await expect(stream).toContainText("Receiving, notices logged only");
  expect(await seriousViolations(page)).toEqual([]);
  // Stop closes it, and the focus goes to the empty-state text, not to the page.
  await stream.getByRole("button", { name: "Stop" }).focus();
  await page.keyboard.press("Enter");
  const empty = page.getByText("No live stream is open.");
  await expect(empty).toBeVisible();
  await expect(empty).toBeFocused();
  // Both toggles send stream_set with both flags, so resuming never lifted the hide.
  const sent = await commands(page);
  expect(sent).toContain("stream_set");
  expect(sent).toContain("stream_stop");
  expect(sent).not.toContain("stream_resume");
});

/** Connects to `address` from the palette, by keyboard. */
async function connect(page: Page, address: string): Promise<void> {
  await openConnect(page);
  await describe(page, address);
  const consent = page.getByRole("alertdialog", {
    name: "Connect to this source?",
  });
  // Cancel takes the focus a frame after the prompt appears; wait for it, then Tab to
  // Connect as a listener would (focusing Connect first lost the race to Cancel).
  await expect(consent.getByRole("button", { name: "Cancel" })).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(consent.getByRole("button", { name: "Connect" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(consent).toBeHidden();
  await expectReady(page, address);
}

async function streamsTab(page: Page): Promise<void> {
  const tab = page.getByRole("tab", { name: "Streams" });
  await tab.focus();
  await page.keyboard.press("Enter");
}

test("b06_t06_stop_moves_the_focus_to_the_next_stream", async ({ page }) => {
  await connect(page, "ws://localhost:8080");
  await connect(page, "ws://localhost:8081");
  await streamsTab(page);
  const first = page.getByRole("group", { name: /localhost:8080/ });
  const second = page.getByRole("group", { name: /localhost:8081/ });
  await first.getByRole("button", { name: "Stop" }).focus();
  await page.keyboard.press("Enter");
  await expect(first).toBeHidden();
  await expect(
    second.getByRole("button", { name: "Listen live" }),
  ).toBeFocused();
});

test("b06_t06_a_failed_stream_control_is_said", async ({ page }) => {
  await connect(page, "ws://localhost:8080");
  await streamsTab(page);
  await page.evaluate(() => {
    (
      Reflect.get(window, "__SONARITHM_MOCK__") as {
        failStreams(on: boolean): void;
      }
    ).failStreams(true);
  });
  const stream = page.getByRole("group", { name: /localhost:8080/ });
  await stream.getByRole("button", { name: "Pause" }).focus();
  await page.keyboard.press("Space");
  // Said assertively, with the app core's reason (the history sits behind the Streams tab).
  await expect(
    page.locator('[data-announcer] [aria-live="assertive"]'),
  ).toHaveText(
    "Could not pause ws://localhost:8080. No open stream has the ID s1.",
  );
});

test("b06_t06_connect_pressed_twice_sends_the_token_once", async ({ page }) => {
  await openConnect(page);
  await describe(page, "ws://localhost:8080");
  const consent = page.getByRole("alertdialog", {
    name: "Connect to this source?",
  });
  await consent.getByRole("button", { name: "Connect" }).dblclick();
  await expect(consent).toBeHidden();
  await expect
    .poll(async () =>
      (await commands(page)).filter((c) => c === "stream_connect"),
    )
    .toEqual(["stream_connect"]);
  // No stale error waits in the dialog the next time it opens.
  await openConnect(page);
  await expect(
    page
      .getByRole("dialog", { name: "Connect to a live stream" })
      .getByRole("textbox", { name: "Address" }),
  ).not.toHaveAttribute("aria-invalid", "true");
});

test("b06_t06_the_closing_prompt_gives_the_focus_to_no_other_control", async ({
  page,
}) => {
  await openConnect(page);
  await describe(page, "ws://localhost:8080");
  const consent = page.getByRole("alertdialog", {
    name: "Connect to this source?",
  });
  await expect(consent.getByRole("button", { name: "Cancel" })).toBeFocused();
  await page.keyboard.press("Tab");
  await page.evaluate(() => {
    const names: string[] = [];
    Reflect.set(window, "__FOCUSED__", names);
    document.addEventListener("focusin", (event) => {
      const target = event.target as HTMLElement;
      if (target.closest("[data-modal-dialog]") !== null) {
        names.push(target.textContent);
      }
    });
  });
  await page.keyboard.press("Enter");
  await expect(
    page
      .getByRole("group", { name: "ws://localhost:8080" })
      .getByRole("button", { name: "Listen live" }),
  ).toBeFocused();
  // The dialog's first form came back for a moment, and a screen reader read it.
  expect(
    await page.evaluate(() => Reflect.get(window, "__FOCUSED__") as string[]),
  ).toEqual([]);
});

test("b06_t06_a_key_pressed_as_the_prompt_closes_keeps_the_focus_where_it_went", async ({
  page,
}) => {
  await openConnect(page);
  await describe(page, "ws://localhost:8080");
  const consent = page.getByRole("alertdialog", {
    name: "Connect to this source?",
  });
  await expect(consent.getByRole("button", { name: "Cancel" })).toBeFocused();
  // The person goes on the moment the prompt is gone, before the browser draws a frame.
  await page.evaluate(() => {
    const seen = new MutationObserver(() => {
      if (document.querySelector("[data-modal-dialog]") !== null) return;
      seen.disconnect();
      const tab = document.querySelector<HTMLElement>('[role="tab"]');
      tab?.focus();
      tab?.dispatchEvent(
        new KeyboardEvent("keydown", { key: "Shift", bubbles: true }),
      );
    });
    seen.observe(document.body, { childList: true, subtree: true });
  });
  await consent.getByRole("button", { name: "Connect" }).press("Enter");
  await expect(
    page.getByRole("group", { name: "ws://localhost:8080" }),
  ).toBeVisible();
  await page.waitForTimeout(500);
  await expect(page.getByRole("tab", { name: "Plot" })).toBeFocused();
});
