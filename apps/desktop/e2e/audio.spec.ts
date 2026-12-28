// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Devices, sonification volume and stop all audio (B01-T08; A11Y-15, T-13, FR-118).
import type { Locator, Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";
import { startOutsideRegions } from "./keyboard.ts";

interface Mock {
  commands(): string[];
  settings(): {
    audio: {
      device: string | null;
      volumeDb: number;
      calibratedLatencyS: Record<string, number>;
    };
    gpu: string;
  };
  unplug(id: string): void;
  fail(command: string, times?: number, code?: string): void;
  hold(command: string): void;
  waiting(command: string): number;
  release(command: string): void;
}

const host = (page: Page) =>
  page.evaluateHandle(() => Reflect.get(window, "__SONARITHM_MOCK__") as Mock);

const stopAllCount = async (page: Page) =>
  (await host(page)).evaluate(
    (m) => m.commands().filter((c) => c === "stop_all").length,
  );

const audio = async (page: Page) =>
  (await host(page)).evaluate((m) => m.settings().audio);

const focused = (page: Page) =>
  page.evaluate(() => document.activeElement?.outerHTML ?? "");

/** The platform's Primary modifier as the app sees it (KB-07; WebKit reports a Mac). */
async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

test.beforeEach(async ({ page }) => {
  await page.goto("/e2e.html");
  await expect(
    page.getByRole("main").getByText("No dataset is open."),
  ).toBeVisible();
});

test("t_13_stop_all_audio_from_every_region_and_from_a_dialog", async ({
  page,
}) => {
  const key = `${await primary(page)}+Period`;
  await startOutsideRegions(page);
  for (let region = 1; region <= 5; region += 1) {
    await page.keyboard.press("F6");
    const before = await focused(page);
    await page.keyboard.press(key);
    await expect.poll(() => stopAllCount(page)).toBe(region);
    // Stopping never moves the focus.
    expect(await focused(page)).toBe(before);
  }
  // Inside a modal dialog, stop all audio still runs (keyboard §2), and the dialog stays.
  await page.keyboard.press(`${await primary(page)}+Comma`);
  const dialog = page.getByRole("dialog", { name: "Preferences" });
  await expect(dialog).toBeVisible();
  await page.keyboard.press(key);
  await expect.poll(() => stopAllCount(page)).toBe(6);
  await expect(dialog).toBeVisible();
});

test("fr_118_preferences_choose_the_device_and_set_the_volume_by_keyboard", async ({
  page,
}) => {
  const opener = await focused(page);
  await page.keyboard.press(`${await primary(page)}+Comma`);
  const dialog = page.getByRole("dialog", { name: "Preferences" });
  await expect(dialog).toBeVisible();

  // The output device: a select of the system default and the listed devices.
  const device = dialog.getByRole("button", { name: /Output device/ });
  await expect(device).toBeEnabled();
  await device.focus();
  await page.keyboard.press("Enter");
  await page.getByRole("option", { name: "Headphones" }).press("Enter");
  await expect.poll(async () => (await audio(page)).device).toBe("headphones");

  // The volume: decibels in the slider's value text; a step down is saved as −1 dB.
  const slider = dialog.getByRole("slider", { name: "Sonification volume" });
  await expect(slider).toHaveAttribute("aria-valuetext", /0 dB/);
  await slider.focus();
  await page.keyboard.press("ArrowLeft");
  await expect.poll(async () => (await audio(page)).volumeDb).toBe(-1);
  await expect(
    dialog.getByText("the system volume does not change", { exact: false }),
  ).toBeVisible();

  expect(await seriousViolations(page)).toEqual([]);

  // Escape closes it and the focus goes back where it was. React Aria restores the focus in
  // the animation frame after the dialog unmounts, so wait for it (WebKit in CI read too early).
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await expect.poll(() => focused(page)).toBe(opener);
});

/** Opens Preferences and returns the dialog and its output select, ready to use. */
async function outputSelect(page: Page) {
  await page.keyboard.press(`${await primary(page)}+Comma`);
  const dialog = page.getByRole("dialog", { name: "Preferences" });
  const device = dialog.getByRole("button", { name: /Output device/ });
  await expect(device).toBeEnabled();
  return { dialog, device };
}

/** Chooses an output by keyboard, until the list is gone and the select has the focus. */
async function choose(page: Page, device: Locator, name: string) {
  await device.focus();
  await page.keyboard.press("Enter");
  await page.getByRole("option", { name }).press("Enter");
  await expect(page.getByRole("option")).toHaveCount(0);
  await expect(device).toBeFocused();
}

const polite = (page: Page) =>
  page.locator('[data-announcer] [aria-live="polite"]');

const logged = (page: Page, text: string) =>
  page
    .getByRole("log", { name: "Announcements", includeHidden: true })
    .getByRole("listitem", { includeHidden: true })
    .filter({ hasText: text });

test("f_304_an_output_unplugged_since_the_dialog_opened_is_refused_in_words", async ({
  page,
}) => {
  const { dialog, device } = await outputSelect(page);
  await (
    await host(page)
  ).evaluate((m) => {
    m.unplug("headphones");
  });
  await choose(page, device, "Headphones");

  // Said and shown, without the device's ID; the old choice stays and keeps the focus.
  const gone =
    "Headphones is no longer available. The output device is still System default.";
  await expect(polite(page)).toHaveText(gone);
  await expect(dialog.getByText(gone)).toBeVisible();
  await expect(device).toHaveAccessibleName(/System default/);
  await expect(device).toBeFocused();
  expect((await audio(page)).device).toBeNull();
  await expect(logged(page, gone)).toHaveCount(1);
  // The announcer has said it, so it describes the select only when the focus comes back
  // (F-294).
  await expect(device).not.toHaveAccessibleDescription(gone);
  await page.keyboard.press("Tab");
  await expect(device).toHaveAccessibleDescription(gone);
  expect(await seriousViolations(page)).toEqual([]);

  // The output that is gone has left the list, and another choice takes the words away.
  await choose(page, device, "Speakers");
  await expect.poll(async () => (await audio(page)).device).toBe("speakers");
  await expect(dialog.getByText(gone)).toHaveCount(0);
  await device.press("Enter");
  await expect(page.getByRole("option")).toHaveText([
    "System default",
    "Speakers",
  ]);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("option")).toHaveCount(0);
  await expect(device).toHaveAccessibleName(/Speakers/);
});

test("f_304_an_output_refused_for_another_reason_is_said_and_can_be_tried_again", async ({
  page,
}) => {
  const { dialog, device } = await outputSelect(page);
  await (
    await host(page)
  ).evaluate((m) => {
    m.fail("device_select", 1, "SNR-APP-007");
  });
  await choose(page, device, "Headphones");
  const failed = "SONARITHM could not switch the output to Headphones.";
  await expect(polite(page)).toHaveText(failed);
  await expect(dialog.getByText(failed)).toBeVisible();
  await expect(device).toHaveAccessibleName(/System default/);

  // It is still in the list, and the next try works.
  await choose(page, device, "Headphones");
  await expect.poll(async () => (await audio(page)).device).toBe("headphones");
  await expect(device).toHaveAccessibleName(/Headphones/);
  await expect(dialog.getByText(failed)).toHaveCount(0);
});

test("f_304_a_refusal_after_the_dialog_closed_is_said_and_not_shown_later", async ({
  page,
}) => {
  const { dialog, device } = await outputSelect(page);
  const mock = await host(page);
  await mock.evaluate((m) => {
    m.unplug("headphones");
    m.hold("device_select");
  });
  await choose(page, device, "Headphones");
  await expect
    .poll(() => mock.evaluate((m) => m.waiting("device_select")))
    .toBe(1);
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await mock.evaluate((m) => {
    m.release("device_select");
  });
  const gone = "Headphones is no longer available.";
  await expect(polite(page)).toContainText(gone);
  await outputSelect(page);
  await expect(dialog.getByText(gone)).toHaveCount(0);
});

test("f_304_a_refusal_is_not_said_once_another_output_was_chosen", async ({
  page,
}) => {
  const { dialog, device } = await outputSelect(page);
  const mock = await host(page);
  await mock.evaluate((m) => {
    m.unplug("headphones");
    m.hold("device_select");
  });
  await choose(page, device, "Headphones");
  await expect
    .poll(() => mock.evaluate((m) => m.waiting("device_select")))
    .toBe(1);
  await choose(page, device, "Speakers");
  await mock.evaluate((m) => {
    m.release("device_select");
  });
  await expect.poll(async () => (await audio(page)).device).toBe("speakers");
  await expect(device).toHaveAccessibleName(/Speakers/);
  await expect(dialog.getByText("no longer available")).toHaveCount(0);
  await expect(logged(page, "no longer available")).toHaveCount(0);
});

test("f_044_the_gpu_switch_saves_the_setting_or_says_why_it_cannot", async ({
  page,
}) => {
  await page.keyboard.press(`${await primary(page)}+Comma`);
  const dialog = page.getByRole("dialog", { name: "Preferences" });
  const gpu = dialog.getByRole("switch", {
    name: "Use the high-performance GPU for plots",
  });
  await expect(gpu).toBeVisible();
  const windows = await page.evaluate(() =>
    navigator.userAgent.includes("Windows"),
  );
  if (windows) {
    await expect(gpu).toHaveAccessibleDescription(
      "Takes effect after a restart.",
    );
    await expect(gpu).toBeEnabled();
    await gpu.focus();
    await page.keyboard.press("Space");
    await expect
      .poll(async () => (await host(page)).evaluate((m) => m.settings().gpu))
      .toBe("highPerformance");
  } else {
    // Only WebView2 can be asked; the reason is visible text, not a tooltip.
    await expect(gpu).toBeDisabled();
    const reason =
      "Only Windows lets SONARITHM choose the GPU; this system makes its own choice.";
    await expect(gpu).toHaveAccessibleDescription(reason);
    await expect(dialog.getByText(reason)).toBeVisible();
  }
  expect(await seriousViolations(page)).toEqual([]);
});

test("f_044_a_gpu_fallback_at_start_up_is_said_in_words", async ({ page }) => {
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_START__", { gpuFallback: true });
  });
  await page.goto("/e2e.html");
  const notice = "The high-performance GPU setting will apply after SONARITHM";
  // Shown in the Status region, and in the announcement history, since it was said
  // (A11Y-24, #502).
  await expect(
    page
      .getByRole("contentinfo")
      .getByRole("paragraph")
      .filter({ hasText: notice }),
  ).toBeVisible();
  await expect(
    page
      .getByRole("log", { name: "Announcements" })
      .getByRole("listitem")
      .filter({ hasText: notice }),
  ).toHaveCount(1);
});

test("b04_t04_preferences_store_the_measured_latency_of_the_selected_device", async ({
  page,
}) => {
  await page.keyboard.press(`${await primary(page)}+Comma`);
  const dialog = page.getByRole("dialog", { name: "Preferences" });
  await expect(dialog).toBeVisible();
  // ADR-0016: for the system default device (Speakers in the mock), in milliseconds.
  const field = dialog.getByRole("textbox", {
    name: "Measured output latency",
  });
  await expect(field).toBeEnabled();
  await field.fill("71");
  await page.keyboard.press("Tab");
  await expect
    .poll(async () => (await audio(page)).calibratedLatencyS)
    .toEqual({ speakers: 0.071 });
  // Only the number changed, with the unit left as the field shows it (F-391).
  await expect(field).toHaveValue("71 ms");
  await field.focus();
  await field.evaluate((input: HTMLInputElement) => {
    input.setSelectionRange(0, 2);
  });
  await page.keyboard.type("85");
  await page.keyboard.press("Tab");
  await expect
    .poll(async () => (await audio(page)).calibratedLatencyS)
    .toEqual({ speakers: 0.085 });
  // Emptying the field removes it, so the playhead uses the system's estimate again.
  await field.fill("");
  await page.keyboard.press("Tab");
  await expect
    .poll(async () => (await audio(page)).calibratedLatencyS)
    .toEqual({});
  expect(await seriousViolations(page)).toEqual([]);
});
