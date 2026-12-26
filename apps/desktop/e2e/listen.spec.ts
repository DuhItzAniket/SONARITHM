// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// "Listen live" by keyboard alone (T-14; ADR-0017): connect, set up, listen, pause, stop.
// The tests drive only what happens outside the app: rows, silence, a lost connection.
import type { Locator, Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { expectNoSeriousViolations } from "./axe.ts";

interface Mock {
  commands(): string[];
  specText(): string | null;
  transport(): { status: string; live: boolean; loaded: boolean };
  arrive(id: string, rows: Record<string, unknown>[], overS: number): void;
}

/** Calls the mock host's `name` in the page. */
const mock = <K extends keyof Mock>(
  page: Page,
  name: K,
  ...args: Parameters<Mock[K]>
) =>
  page.evaluate(
    ([key, rest]) => {
      const host = Reflect.get(window, "__SONARITHM_MOCK__") as Record<
        string,
        (...values: unknown[]) => unknown
      >;
      return host[key]?.(...rest);
    },
    [name, args] as const,
  ) as Promise<ReturnType<Mock[K]>>;

const press = async (page: Page, key: string) => {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  await page.keyboard.press(`${mac ? "Meta" : "Control"}+${key}`);
};

/** Runs a palette command by its name. */
async function run(page: Page, command: string): Promise<void> {
  await press(page, "Shift+P");
  await expect(
    page.getByRole("dialog", { name: "Command palette" }),
  ).toBeVisible();
  await page.keyboard.type(command);
  await page.keyboard.press("Enter");
}

/** Connects to `address` from the palette, as a listener would. */
async function connect(page: Page, address: string): Promise<void> {
  await run(page, "Connect to a live stream");
  await page
    .getByRole("dialog", { name: "Connect to a live stream" })
    .getByRole("textbox", { name: "Address" })
    .fill(address);
  await page.keyboard.press("Enter");
  const consent = page.getByRole("dialog", { name: "Connect to this source?" });
  await expect(consent.getByRole("button", { name: "Cancel" })).toBeFocused();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  await expect(consent).toBeHidden();
}

const URL = "ws://localhost:8080";
const stream = (page: Page, name = URL) =>
  page.getByRole("group", { name, exact: true });
const listenLive = (page: Page, name = URL) =>
  stream(page, name).getByRole("button", { name: "Listen live" });
const setup = (page: Page, name = URL) =>
  page.getByRole("dialog", { name: `Listen to ${name}` });
const toolbar = (page: Page) =>
  page.getByRole("toolbar", { name: "Transport" });
const polite = (page: Page) =>
  page.locator('[data-announcer] [aria-live="polite"]');

/** Ten rows of a sensor, one a second: `t` counts seconds and `load` moves. */
const rows = (count = 10) =>
  Array.from({ length: count }, (_, i) => ({
    t: 100 + i,
    load: [12.5, 40, 71.2, 30][i % 4],
    state: "on",
  }));

const spec = async (page: Page) =>
  JSON.parse((await mock(page, "specText")) ?? "null") as {
    data: { source: Record<string, unknown> };
    substrate: { time: Record<string, unknown> };
    tracks: { channels: { pitch: { field: string; scale: unknown } } }[];
    analysis?: unknown;
  } | null;

/** Changes a number field and leaves it. */
async function type(field: Locator, value: string): Promise<void> {
  await field.fill(value);
  await field.press("Tab");
}

test.beforeEach(async ({ page }) => {
  await page.goto("/e2e.html");
  await expect(
    page.getByRole("main").getByText("No dataset is open."),
  ).toBeVisible();
});

test("t_14_connect_set_up_listen_pause_and_stop_by_keyboard", async ({
  page,
  browserName,
}) => {
  await connect(page, URL);
  // The new stream's "Listen live" has the focus, and says that it asks first.
  await expect(listenLive(page)).toBeFocused();
  await expect(listenLive(page)).toHaveAccessibleDescription(
    "Asks what to hear first.",
  );
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "false");
  await mock(page, "arrive", "s1", rows(), 9);

  await page.keyboard.press("Enter");
  const start = setup(page).getByRole("button", { name: "Listen live" });
  // Everything is suggested, so Enter alone is enough; the description says for what.
  await expect(start).toBeFocused();
  await expect(start).toHaveAccessibleDescription(
    "Plays load along t. The project saves the stream's name and address, without any password. The data that comes is not saved.",
  );
  await expectNoSeriousViolations(page, browserName);
  await page.keyboard.press("Enter");
  await expect(setup(page)).toHaveCount(0);
  // The focus is back on the button, which is pressed now.
  await expect(listenLive(page)).toBeFocused();
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "true");
  await expect(stream(page)).toContainText("Listening live.");
  await expect(polite(page)).toContainText(`Listening live to ${URL}`);
  expect((await spec(page))?.tracks[0]?.channels.pitch).toEqual({
    field: "load",
    scale: { domain: [12, 72] },
  });

  const pause = toolbar(page).getByRole("button", { name: "Pause" });
  await pause.focus();
  await page.keyboard.press("Enter");
  await expect(
    toolbar(page).getByRole("button", { name: "Play" }),
  ).toBeFocused();
  await expect(stream(page)).toContainText("Listening live, paused.");
  await page.keyboard.press("Enter");
  await expect(stream(page)).toContainText("Listening live.");

  const stop = toolbar(page).getByRole("button", { name: "Stop" });
  await stop.focus();
  await page.keyboard.press("Enter");
  // Stop ends the listening and is unavailable then, so the focus goes to the stream.
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "false");
  await expect(listenLive(page)).toBeFocused();
  await expect(polite(page)).toContainText(`Stopped listening to ${URL}.`);
  expect((await mock(page, "transport")).loaded).toBe(false);
  // The connection stays, and the stream is set up now.
  await expect(stream(page)).toContainText("Receiving");
  await expect(listenLive(page)).toHaveAccessibleDescription("");
  await page.keyboard.press("Enter");
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "true");
  await expect(setup(page)).toHaveCount(0);
  // The same button ends it.
  await page.keyboard.press("Enter");
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "false");
  await expect(listenLive(page)).toBeFocused();
});

test("listen_live_the_setup_waits_for_the_first_data_and_then_stays", async ({
  page,
  browserName,
}) => {
  await connect(page, URL);
  await expect(listenLive(page)).toBeFocused();
  await page.keyboard.press("Enter");
  const cancel = setup(page).getByRole("button", { name: "Cancel" });
  await expect(cancel).toBeFocused();
  await expect(cancel).toHaveAccessibleDescription(
    `Waiting for data from ${URL}. A few seconds of it show what can be heard.`,
  );
  await expect(
    setup(page).getByRole("button", { name: "Listen live" }),
  ).toHaveCount(0);
  await expectNoSeriousViolations(page, browserName);
  // One row does not tell the time from the value.
  await mock(page, "arrive", "s1", rows(1), 0);
  await mock(page, "arrive", "s1", rows(4).slice(1), 3);
  await expect(polite(page)).toContainText(
    "The first data has come. You can choose what to hear now.",
  );
  // The focus stays where it was.
  await expect(cancel).toBeFocused();
  const high = setup(page).getByRole("textbox", { name: "Highest value" });
  await expect(high).toHaveValue("72");
  // Later rows with a wider range change nothing under a person who is choosing.
  await mock(page, "arrive", "s1", [{ t: 104, load: 900, state: "on" }], 4);
  await page.waitForTimeout(1_500);
  await expect(high).toHaveValue("72");
  await page.keyboard.press("Escape");
  await expect(setup(page)).toHaveCount(0);
  await expect(listenLive(page)).toBeFocused();
  expect(await mock(page, "commands")).not.toContain("spec_live");
});

test("listen_live_every_choice_reaches_the_spec", async ({
  page,
  browserName,
}) => {
  await connect(page, URL);
  await mock(
    page,
    "arrive",
    "s1",
    rows().map((row, i) => ({ ...row, heat: 20 + (i % 3) })),
    9,
  );
  await listenLive(page).press("Enter");
  const dialog = setup(page);
  await dialog.getByRole("button", { name: /Value to hear/ }).focus();
  await page.keyboard.press("Enter");
  // Text cannot be heard, so it is not offered.
  await expect(page.getByRole("option", { name: "state" })).toHaveCount(0);
  await page.getByRole("option", { name: "heat" }).press("Enter");
  // Another value starts with its own range.
  const low = dialog.getByRole("textbox", { name: "Lowest value" });
  await expect(low).toHaveValue("20");
  await dialog.getByRole("button", { name: /Time/ }).focus();
  await page.keyboard.press("Enter");
  await page.getByRole("option", { name: "As it arrives" }).press("Enter");
  await dialog
    .getByRole("switch", { name: "Chime for unusual values" })
    .press("Space");
  // The range is checked only when it is used.
  await type(low, "50");
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  const start = dialog.getByRole("button", { name: "Listen live" });
  await expect(start).toHaveAccessibleDescription(
    /^Plays heat as it arrives\./,
  );
  await start.press("Enter");
  await expect(dialog.getByRole("alert")).toHaveText(
    "The lowest value must be below the highest.",
  );
  await expectNoSeriousViolations(page, browserName);
  expect(await mock(page, "commands")).not.toContain("spec_live");
  await type(low, "19.5");
  await start.press("Enter");
  await expect(dialog).toHaveCount(0);
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "true");
  const made = await spec(page);
  expect(made?.tracks[0]?.channels.pitch).toEqual({
    field: "heat",
    scale: { domain: [19.5, 22] },
  });
  expect(made?.substrate.time).toEqual({ pace: { pointsPerSecond: 1 } });
  expect(made?.analysis).toBeDefined();
});

test("listen_live_a_stream_without_numbers_says_that_nothing_can_be_heard", async ({
  page,
}) => {
  await connect(page, URL);
  await mock(page, "arrive", "s1", [{ state: "on" }, { state: "off" }], 3);
  await listenLive(page).press("Enter");
  const cancel = setup(page).getByRole("button", { name: "Cancel" });
  await expect(cancel).toBeFocused();
  await expect(cancel).toHaveAccessibleDescription(
    `Nothing from ${URL} can be heard: it has no field with numbers.`,
  );
});

test("listen_live_works_from_the_palette_with_none_one_or_several_streams", async ({
  page,
}) => {
  // None: it asks for one first.
  await run(page, "Listen live");
  await expect(
    page.getByRole("dialog", { name: "Connect to a live stream" }),
  ).toBeVisible();
  await page.keyboard.press("Escape");
  await connect(page, URL);
  await mock(page, "arrive", "s1", rows(), 9);
  await run(page, "Listen live");
  await setup(page).getByRole("button", { name: "Listen live" }).press("Enter");
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "true");
  // A second stream: the command ends the one that is heard.
  const other = "ws://localhost:8081";
  await connect(page, other);
  await run(page, "Listen live");
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "false");
  // Several and none heard: the Streams tab, where each has its button.
  await run(page, "Listen live");
  await expect(listenLive(page)).toBeFocused();
  // Setting up asks which.
  await run(page, "Set up live listening");
  const which = page.getByRole("dialog", { name: "Set up which stream?" });
  await expect(which.getByRole("row", { name: URL })).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(setup(page, other)).toBeVisible();
});

test("listen_live_the_views_say_that_they_show_other_data", async ({
  page,
}) => {
  await connect(page, URL);
  await mock(page, "arrive", "s1", rows(), 9);
  await listenLive(page).press("Enter");
  await setup(page).getByRole("button", { name: "Listen live" }).press("Enter");
  const plot = page.getByRole("tabpanel", { name: "Plot" });
  await expect(plot).toContainText("The live stream's data is not shown here.");
  await press(page, "O");
  await page.keyboard.type("C:/data/temps.csv");
  await page.keyboard.press("Enter");
  await expect(plot).toContainText("This is temps.csv, not the live stream.");
  await page.getByRole("tab", { name: "Table" }).press("Enter");
  await expect(page.getByRole("tabpanel", { name: "Table" })).toContainText(
    "This is temps.csv, not the live stream.",
  );
  await listenLive(page).press("Enter");
  await expect(page.getByRole("main")).not.toContainText("live stream");
});

/** Opens a data file and makes its sound, so that a live setup replaces a spec. */
async function chooseFile(page: Page): Promise<void> {
  await press(page, "O");
  const field = page
    .getByRole("dialog", { name: "Open a project, data or chart file" })
    .getByRole("textbox", { name: "File" });
  await field.fill("C:/data/temps.csv");
  await field.press("Enter");
  await expect(field).toHaveCount(0);
  await run(page, "Choose what to hear");
  await page.getByRole("button", { name: "Make the sound" }).press("Enter");
  await expect(polite(page)).toContainText("Ready to play");
}

const compiles = async (page: Page) =>
  (await mock(page, "commands")).filter((c) => c === "compile").length;

test("listen_live_the_old_spec_plays_again_after_undo_and_the_end_of_listening", async ({
  page,
}) => {
  await chooseFile(page);
  await connect(page, URL);
  await mock(page, "arrive", "s1", rows(), 9);
  await listenLive(page).press("Enter");
  const start = setup(page).getByRole("button", { name: "Listen live" });
  await expect(start).toHaveAccessibleDescription(
    /This replaces the project's spec; Undo brings the old spec back\./,
  );
  await start.press("Enter");
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "true");
  const before = await compiles(page);
  // Undo gives the old spec back, but the stream is still heard, and that is said.
  await page.getByRole("tab", { name: "Plot" }).focus();
  await press(page, "Z");
  await expect(polite(page)).toContainText(
    "The live sound goes on until you stop listening.",
  );
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "true");
  await page.waitForTimeout(1_000);
  expect(await compiles(page)).toBe(before);
  // Once listening ends, the old sound is made again, once, so Play works.
  await run(page, "Listen live");
  await expect
    .poll(async () => (await mock(page, "transport")).loaded)
    .toBe(true);
  await page.waitForTimeout(1_000);
  expect(await compiles(page)).toBe(before + 1);
  await toolbar(page).getByRole("button", { name: "Play" }).press("Enter");
  await expect
    .poll(async () => (await mock(page, "transport")).status)
    .toBe("playing");
});

test("listen_live_undo_after_the_end_of_listening_makes_the_old_sound_again", async ({
  page,
}) => {
  await chooseFile(page);
  await connect(page, URL);
  await mock(page, "arrive", "s1", rows(), 9);
  await listenLive(page).press("Enter");
  await setup(page).getByRole("button", { name: "Listen live" }).press("Enter");
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "true");
  // The dialog has given the focus back.
  await expect(listenLive(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "false");
  // The stream's spec is still there, and a compile of it would load nothing.
  const before = await compiles(page);
  await page.waitForTimeout(1_000);
  expect(await compiles(page)).toBe(before);
  await page.getByRole("tab", { name: "Plot" }).focus();
  await press(page, "Z");
  await expect
    .poll(async () => (await mock(page, "transport")).loaded)
    .toBe(true);
  await expect(polite(page)).not.toContainText("goes on");
});

test("listen_live_stop_all_audio_cancels_a_start_that_waits_for_data", async ({
  page,
}) => {
  await connect(page, URL);
  await mock(page, "arrive", "s1", rows(), 9);
  await listenLive(page).press("Enter");
  await setup(page).getByRole("button", { name: "Listen live" }).press("Enter");
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "true");
  // The dialog has given the focus back.
  await expect(listenLive(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "false");
  // The same stream again, now from a new connection that has no data yet.
  await stream(page).getByRole("button", { name: "Stop" }).press("Enter");
  await expect(stream(page)).toHaveCount(0);
  await connect(page, URL);
  await expect(listenLive(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(stream(page)).toContainText("Listening live, waiting for data.");
  await expect(
    toolbar(page).getByRole("button", { name: "Pause" }),
  ).not.toHaveAttribute("aria-disabled", "true");
  await press(page, "Period");
  await expect(stream(page)).toContainText("Listening live, paused.");
  await mock(page, "arrive", "s2", rows(), 9);
  // A11Y-15: the data that comes later starts nothing by itself.
  await expect
    .poll(async () => (await mock(page, "transport")).loaded)
    .toBe(true);
  expect((await mock(page, "transport")).status).toBe("paused");
});
