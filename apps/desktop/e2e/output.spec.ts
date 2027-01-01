// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Sending the notes to other programs, by keyboard (C04-T09; ADR-0012, ADR-0017 "Live
// output"): nothing is opened before a person's choice, and what is open is always shown.
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";
import { runCommand } from "./command-palette.ts";

interface Mock {
  commands(): string[];
  sentTo(): unknown[];
  loadScore(durationS: number): void;
  plugMidi(ports: string[]): void;
  blockOutput(): void;
  endOutput(kind: string, reason: string): void;
}

const mock = (page: Page) =>
  page.evaluateHandle(() => Reflect.get(window, "__SONARITHM_MOCK__") as Mock);
const sentTo = async (page: Page) =>
  (await mock(page)).evaluate((m) => m.sentTo());
const plug = async (page: Page, ports: string[]) =>
  (await mock(page)).evaluate((m, names) => {
    m.plugMidi(names);
  }, ports);
const dialog = (page: Page) =>
  page.getByRole("dialog", { name: "Send to other programs" });
const question = (page: Page) =>
  page.getByRole("alertdialog", { name: "Send the notes there?" });
const address = (page: Page) =>
  dialog(page).getByRole("textbox", { name: "Address and port" });
const line = (page: Page) => page.getByTestId("output-status");
const polite = (page: Page) =>
  page.locator('[data-announcer] [aria-live="polite"]');

async function open(page: Page): Promise<void> {
  await runCommand(page, "Send to other programs");
  await expect(dialog(page)).toBeVisible();
}

/** Types an address and goes on to the question. */
async function ask(page: Page, to: string): Promise<void> {
  await address(page).fill(to);
  await page.keyboard.press("Enter");
}

test.beforeEach(async ({ page }) => {
  await page.goto("/e2e.html");
  await expect(
    page.getByRole("main").getByText("No dataset is open."),
  ).toBeVisible();
});

test("adr_0012_the_question_names_the_address_and_comes_before_the_socket", async ({
  page,
}) => {
  await expect(line(page)).toHaveCount(0);
  await open(page);
  await expect(dialog(page)).toHaveAccessibleDescription(
    /The volume in SONARITHM does not reach the other program\. Turn that one down first\./,
  );
  // No address is offered: a person types it.
  await expect(address(page)).toHaveValue("");
  await ask(page, "192.168.1.20:9000");
  await expect(question(page)).toHaveAccessibleDescription(
    /^SONARITHM will send every note over the network to 192\.168\.1\.20:9000 while the sound plays\. Whoever receives them can work out your data from the pitches\. Nothing is sent before you start\.\s*Nothing plays yet\. The next sound you make is sent there\.$/,
  );
  expect(await seriousViolations(page)).toEqual([]);
  // Enter on the question is Cancel.
  const cancel = question(page).getByRole("button", { name: "Cancel" });
  await expect(cancel).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(question(page)).toHaveCount(0);
  expect(await sentTo(page)).toEqual([]);
  await expect(line(page)).toHaveCount(0);

  await open(page);
  // Within the session the address is there again; nothing was opened with it.
  await expect(address(page)).toHaveValue("192.168.1.20:9000");
  await address(page).focus();
  await page.keyboard.press("Enter");
  await question(page)
    .getByRole("button", { name: "Start sending" })
    .press("Enter");
  await expect(question(page)).toHaveCount(0);
  await expect(polite(page)).toHaveText("OSC output started.");
  expect(await sentTo(page)).toEqual([
    { kind: "osc", address: "192.168.1.20:9000" },
  ]);
  // Shown for as long as it is open, and not where to.
  await expect(line(page)).toContainText(
    "Sending notes as OSC over the network.",
  );
  await expect(line(page)).not.toContainText("192.168");
});

test("adr_0012_this_computer_is_told_from_another_one", async ({ page }) => {
  await (
    await mock(page)
  ).evaluate((m) => {
    m.loadScore(5);
  });
  await open(page);
  await ask(page, "localhost:57120");
  await expect(question(page)).toHaveAccessibleDescription(
    "SONARITHM will send every note to 127.0.0.1:57120, on this computer, while the sound plays. Nothing is sent before you start.",
  );
});

test("adr_0012_an_address_that_is_refused_says_why_at_the_field", async ({
  page,
}) => {
  await open(page);
  for (const [wrong, why] of [
    ["example.com:9000", /Type an IP address and a port/],
    ["255.255.255.255:9000", /Type the address of one computer/],
  ] as const) {
    await ask(page, wrong);
    await expect(address(page)).toHaveAccessibleDescription(why);
    await expect(address(page)).toBeFocused();
    await expect(address(page)).toHaveAttribute("aria-invalid", "true");
  }
  // One that the system refuses when it is opened leads back to the field too.
  await (
    await mock(page)
  ).evaluate((m) => {
    m.blockOutput();
  });
  await ask(page, "192.168.1.255:9000");
  await question(page)
    .getByRole("button", { name: "Start sending" })
    .press("Enter");
  await expect(address(page)).toHaveAccessibleDescription(
    /does not allow sending to that address/,
  );
  await expect(address(page)).toBeFocused();
  expect(await sentTo(page)).toEqual([]);
});

test("c04_t09_a_midi_port_is_looked_for_chosen_and_started", async ({
  page,
}) => {
  // The MIDI service is asked when the dialog opens, and not before.
  const lists = async () =>
    (await (await mock(page)).evaluate((m) => m.commands())).filter(
      (command) => command === "live_outputs",
    ).length;
  const before = await lists();
  await open(page);
  await expect.poll(lists).toBe(before + 1);
  await expect(dialog(page)).toContainText("No MIDI port was found.");
  await plug(page, ["Synth", "Piano"]);
  await dialog(page)
    .getByRole("button", { name: "Look for ports again" })
    .press("Enter");
  const port = dialog(page).getByRole("button", {
    name: /MIDI port of this computer$/,
  });
  await expect(port).toHaveAccessibleDescription(
    /Some ports belong to a network driver/,
  );
  await port.press("Enter");
  await page.getByRole("option", { name: "Piano" }).press("Enter");
  // The devices changed meanwhile: what is at that place now does not get the notes.
  await plug(page, ["Piano"]);
  const start = dialog(page).getByRole("button", {
    name: "Start sending MIDI",
  });
  await start.press("Enter");
  await expect(port).toHaveAccessibleDescription(/The MIDI ports have changed/);
  await expect(port).toBeFocused();
  expect(await sentTo(page)).toEqual([]);
  await dialog(page)
    .getByRole("button", { name: "Look for ports again" })
    .press("Enter");
  await expect(port).toContainText("Piano");
  await start.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  await expect(polite(page)).toHaveText("MIDI output started.");
  expect(await sentTo(page)).toEqual([
    { kind: "midi", port: 0, name: "Piano" },
  ]);
  await expect(line(page)).toContainText("Sending notes as MIDI.");
});

test("adr_0012_sending_is_shown_with_sonification_off_and_ends_in_three_places", async ({
  page,
}) => {
  await plug(page, ["Synth"]);
  const start = async () => {
    await open(page);
    await dialog(page)
      .getByRole("button", { name: "Start sending MIDI" })
      .press("Enter");
    await expect(line(page)).toBeVisible();
  };
  await start();
  await runCommand(page, "Sonification on or off");
  await expect(line(page)).toContainText("Sending notes as MIDI.");
  expect(await seriousViolations(page)).toEqual([]);

  // In the Status region: the button goes away, and the region has the focus.
  await line(page).getByRole("button", { name: "Stop sending" }).press("Enter");
  await expect(line(page)).toHaveCount(0);
  await expect(polite(page)).toHaveText(
    "Nothing is sent to other programs any more.",
  );
  await expect(page.locator('[data-region="status"]')).toBeFocused();

  // From the palette.
  await start();
  await runCommand(page, "Stop sending");
  await expect(line(page)).toHaveCount(0);

  // In the dialog, which names the port; what is there instead has the focus.
  await start();
  await open(page);
  await expect(dialog(page)).toContainText("Sending to Synth.");
  await dialog(page)
    .getByRole("button", { name: "Stop sending MIDI" })
    .press("Enter");
  await expect(
    dialog(page).getByRole("button", { name: /MIDI port of this computer$/ }),
  ).toBeFocused();
});

test("c04_t09_one_that_ends_by_itself_is_no_longer_shown", async ({ page }) => {
  await plug(page, ["Synth"]);
  await open(page);
  await dialog(page)
    .getByRole("button", { name: "Start sending MIDI" })
    .press("Enter");
  await expect(line(page)).toBeVisible();
  await (
    await mock(page)
  ).evaluate((m) => {
    m.endOutput("midi", "failed");
  });
  await expect(line(page)).toHaveCount(0);
});
