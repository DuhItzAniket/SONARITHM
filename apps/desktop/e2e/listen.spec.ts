// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// "Listen live" by keyboard alone (T-14; ADR-0017): connect, set up, listen, pause, stop.
// The tests drive only what happens outside the app: rows, silence, a lost connection.
import type { Locator, Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";

interface Mock {
  commands(): string[];
  specText(): string | null;
  transport(): { status: string; live: boolean; loaded: boolean };
  arrive(id: string, rows: Record<string, unknown>[], overS: number): void;
  silence(id: string, on: boolean): void;
  lose(id: string, on: boolean): void;
  breakWindow(reason: string): void;
  leaveRange(): void;
  fallBehind(): void;
  hold(command: string): void;
  release(command: string): void;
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
  const consent = page.getByRole("alertdialog", {
    name: "Connect to this source?",
  });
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
    tracks: {
      mark: string;
      channels: { pitch: { field: string; scale: unknown } };
    }[];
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
  expect(await seriousViolations(page)).toEqual([]);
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
  expect(await seriousViolations(page)).toEqual([]);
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

test("listen_live_every_choice_reaches_the_spec", async ({ page }) => {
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
  expect(await seriousViolations(page)).toEqual([]);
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

/** Opens the project `path`, typed. */
async function openProject(page: Page, path: string): Promise<void> {
  await press(page, "O");
  const field = page
    .getByRole("dialog", { name: "Open a project, data or chart file" })
    .getByRole("textbox", { name: "File" });
  await field.fill(path);
  await field.press("Enter");
  await expect(field).toHaveCount(0);
}

test("listen_live_a_reopened_project_says_what_it_plays_and_plays_it_once_connected", async ({
  page,
}) => {
  await openProject(page, "C:/work/live.sonarithm");
  // One message: that it opened, and what to do to hear it. No alert.
  await expect(polite(page)).toHaveText(
    `live opened. It plays the live stream ${URL}. To hear it, use "Connect to a live stream…" in the command palette.`,
  );
  await expect(
    page.locator('[data-announcer] [aria-live="assertive"]'),
  ).toHaveText("");
  // It never connects by itself (ADR-0012).
  expect(await mock(page, "commands")).not.toContain("stream_connect");
  await expect(
    toolbar(page).getByRole("button", { name: "Play" }),
  ).toHaveAccessibleDescription(/This project plays a live stream\./);
  await connect(page, URL);
  // The project's own sound: nothing is asked.
  await expect(listenLive(page)).toBeFocused();
  await expect(listenLive(page)).toHaveAccessibleDescription("");
  await mock(page, "arrive", "s1", rows(), 9);
  await page.keyboard.press("Enter");
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "true");
  expect(await mock(page, "commands")).not.toContain("spec_live");
  // Opening it again ends the listening; the connection is still there, and that is said.
  await openProject(page, "C:/work/live.sonarithm");
  await expect(polite(page)).toContainText(
    `It plays the live stream ${URL}. "Listen live" in the Streams tab starts it.`,
  );
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "false");
});

test("listen_live_a_reopened_file_asks_for_its_full_path", async ({ page }) => {
  await openProject(page, "C:/work/live-file.sonarithm");
  await expect(polite(page)).toHaveText(
    'live-file opened. It plays the live stream sensor.csv. To hear it, use "Connect to a live stream…" in the command palette and give the file\'s full path again.',
  );
});

test("listen_live_a_stream_with_another_address_can_keep_the_projects_sound", async ({
  page,
}) => {
  await openProject(page, "C:/work/live.sonarithm");
  const moved = "ws://localhost:9000";
  await connect(page, moved);
  await expect(listenLive(page, moved)).toBeFocused();
  await page.keyboard.press("Enter");
  const dialog = setup(page, moved);
  const keep = dialog.getByRole("radio", {
    name: "Keep this project's sound settings",
  });
  await expect(keep).toBeChecked();
  // No rows are needed for that, so Enter alone is enough.
  const start = dialog.getByRole("button", { name: "Listen live" });
  await expect(start).toBeFocused();
  expect(await seriousViolations(page)).toEqual([]);
  // Choosing again needs them.
  await keep.focus();
  await page.keyboard.press("ArrowDown");
  await expect(start).toHaveCount(0);
  await expect(dialog).toContainText(`Waiting for data from ${moved}.`);
  await page.keyboard.press("ArrowUp");
  await start.press("Enter");
  await expect(listenLive(page, moved)).toHaveAttribute("aria-pressed", "true");
  await expect(stream(page, moved)).toContainText("waiting for data");
  const made = await spec(page);
  expect(made).toMatchObject({
    name: "mine",
    data: { source: { url: moved } },
  });
});

test("listen_live_saving_and_closing_say_that_received_data_is_not_kept", async ({
  page,
}) => {
  await connect(page, URL);
  await mock(page, "arrive", "s1", rows(), 9);
  await listenLive(page).press("Enter");
  await setup(page).getByRole("button", { name: "Listen live" }).press("Enter");
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "true");
  const sentence = `Data from the live stream ${URL} is not saved, only where it comes from.`;
  await press(page, "N");
  const ask = page.getByRole("alertdialog", {
    name: "Save the changes to Untitled project?",
  });
  await expect(ask).toContainText(sentence);
  await ask.getByRole("button", { name: "Save", exact: true }).press("Enter");
  const saveAs = page.getByRole("dialog", { name: "Save the project as" });
  // The first control is described by it.
  const choose = saveAs.getByRole("button", { name: "Choose where to save…" });
  await expect(choose).toBeFocused();
  await expect(choose).toHaveAccessibleDescription(sentence);
  await page.keyboard.press("Escape");
  // Cancelled: the stream is still heard.
  await expect(saveAs).toHaveCount(0);
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "true");
});

test("listen_live_changes_to_the_spec_say_once_when_they_are_heard", async ({
  page,
}) => {
  await connect(page, URL);
  await mock(page, "arrive", "s1", rows(), 9);
  await listenLive(page).press("Enter");
  await setup(page).getByRole("button", { name: "Listen live" }).press("Enter");
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "true");
  await expect(listenLive(page)).toBeFocused();
  const LATER =
    "You will hear changes to the sound when you stop listening and start again.";
  const log = page.locator('[role="log"][aria-label="Announcements"]');
  await page.getByRole("tab", { name: "Announcements" }).press("Enter");
  await expect(log).not.toContainText(LATER);
  await run(page, "Analysis mode");
  await expect(log.getByText(LATER)).toHaveCount(1);
  await run(page, "Monitoring mode");
  await page.waitForTimeout(500);
  await expect(log.getByText(LATER)).toHaveCount(1);
  // Undo changes nothing in what is heard either, but the spec is still the stream's.
  await expect(log).not.toContainText("The live sound goes on");
});

test("listen_live_goes_on_through_silence_and_a_lost_connection", async ({
  page,
}) => {
  await connect(page, URL);
  await mock(page, "arrive", "s1", rows(), 9);
  await listenLive(page).press("Enter");
  await setup(page).getByRole("button", { name: "Listen live" }).press("Enter");
  await expect(stream(page)).toContainText("Listening live. Receiving");
  await mock(page, "silence", "s1", true);
  await expect(stream(page)).toContainText("Listening live. No new data.");
  await mock(page, "lose", "s1", true);
  await expect(stream(page)).toContainText(
    "Listening live. Lost, trying again",
  );
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "true");
  await mock(page, "lose", "s1", false);
  await expect(stream(page)).toContainText("Listening live. Receiving");
  // The stream itself is stopped: listening ends with it, and the focus has a place.
  await stream(page).getByRole("button", { name: "Stop" }).press("Enter");
  await expect(page.getByText("No live stream is open.")).toBeFocused();
  expect((await mock(page, "transport")).live).toBe(false);
});

test("listen_live_with_speech_off_the_first_data_is_only_logged", async ({
  page,
}) => {
  await run(page, "speech on or off");
  await expect(polite(page)).toContainText("Speech off");
  await connect(page, URL);
  await expect(listenLive(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(
    setup(page).getByRole("button", { name: "Cancel" }),
  ).toBeFocused();
  await mock(page, "arrive", "s1", rows(), 9);
  await expect(
    setup(page).getByRole("button", { name: "Listen live" }),
  ).toBeVisible();
  await expect(polite(page)).not.toContainText("first data");
  await page.keyboard.press("Escape");
  await page.getByRole("tab", { name: "Announcements" }).press("Enter");
  await expect(
    page.getByRole("tabpanel", { name: "Announcements" }),
  ).toContainText("The first data has come.");
});

test("listen_live_a_start_that_fails_gives_the_old_spec_back", async ({
  page,
}) => {
  await openProject(page, "C:/work/live-no-pace.sonarithm");
  const before = await mock(page, "specText");
  await connect(page, "ws://localhost:9000");
  await expect(listenLive(page, "ws://localhost:9000")).toBeFocused();
  await page.keyboard.press("Enter");
  const dialog = setup(page, "ws://localhost:9000");
  const start = dialog.getByRole("button", { name: "Listen live" });
  await expect(start).toBeFocused();
  await page.keyboard.press("Enter");
  // The new spec was made, but it cannot be played: the person has the old one.
  await expect(dialog.getByRole("alert")).toHaveText(
    "The sound could not be made, and nothing was changed. The spec cannot play live: its pace gives new rows no fixed place.",
  );
  await expect(start).toBeFocused();
  expect(await seriousViolations(page)).toEqual([]);
  expect(await mock(page, "specText")).toBe(before);
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  expect((await mock(page, "transport")).live).toBe(false);
});

for (const held of ["spec_live", "live_start"]) {
  test(`listen_live_cancel_while_${held}_runs_gives_the_old_spec_and_sound_back`, async ({
    page,
  }) => {
    await chooseFile(page);
    const before = await mock(page, "specText");
    await connect(page, URL);
    await mock(page, "arrive", "s1", rows(), 9);
    await listenLive(page).press("Enter");
    const start = setup(page).getByRole("button", { name: "Listen live" });
    await expect(start).toBeFocused();
    await mock(page, "hold", held);
    await page.keyboard.press("Enter");
    await page.keyboard.press("Escape");
    await expect(setup(page)).toHaveCount(0);
    await mock(page, "release", held);
    await expect.poll(() => mock(page, "specText")).toBe(before);
    await expect
      .poll(async () => {
        const { live, loaded } = await mock(page, "transport");
        return { live, loaded };
      })
      .toEqual({ live: false, loaded: true });
    await expect(listenLive(page)).toHaveAttribute("aria-pressed", "false");
    await toolbar(page).getByRole("button", { name: "Play" }).press("Enter");
    await expect
      .poll(async () => (await mock(page, "transport")).status)
      .toBe("playing");
  });
}

test("listen_live_the_first_data_means_nothing_to_someone_who_keeps_the_sound", async ({
  page,
}) => {
  await openProject(page, "C:/work/live.sonarithm");
  const moved = "ws://localhost:9000";
  await connect(page, moved);
  await expect(listenLive(page, moved)).toBeFocused();
  await page.keyboard.press("Enter");
  const dialog = setup(page, moved);
  await expect(
    dialog.getByRole("button", { name: "Listen live" }),
  ).toBeFocused();
  await mock(page, "arrive", "s1", rows(), 9);
  await page.waitForTimeout(1_500);
  await expect(polite(page)).not.toContainText("first data");
  // The choices are there all the same for someone who changes their mind.
  await dialog
    .getByRole("radio", { name: "Keep this project's sound settings" })
    .focus();
  await page.keyboard.press("ArrowDown");
  await expect(
    dialog.getByRole("textbox", { name: "Highest value" }),
  ).toHaveValue("72");
});

test("listen_live_the_explorer_and_the_export_say_why_they_do_nothing", async ({
  page,
}) => {
  await chooseFile(page);
  await connect(page, URL);
  await mock(page, "arrive", "s1", rows(), 9);
  await listenLive(page).press("Enter");
  await setup(page).getByRole("button", { name: "Listen live" }).press("Enter");
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "true");
  await expect(listenLive(page)).toBeFocused();
  // The start has been said, so the answer to the key is the last thing said.
  await expect(polite(page)).toContainText("Listening live to");
  const WHY =
    "The explorer is not available while you listen live. Stop listening first.";
  const explorer = page.getByRole("application", { name: /^Chart explorer/ });
  await expect(explorer).toHaveAccessibleDescription(new RegExp(WHY));
  await explorer.focus();
  await page.keyboard.press("ArrowRight");
  await expect(polite(page)).toContainText(WHY);
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "true");
  await page.evaluate(() => {
    Reflect.set(window, "__SONARITHM_MOCK_SAVE__", "C:/out/live.wav");
  });
  await press(page, "E");
  const dialog = page.getByRole("dialog", { name: "Export audio" });
  await dialog.getByRole("button", { name: "Choose file…" }).press("Enter");
  await dialog
    .getByRole("button", { name: "Export", exact: true })
    .press("Enter");
  await expect(dialog).toContainText(
    "Export not started: The sound of a live stream cannot be exported. Stop listening live first.",
  );
});

const NO_WINDOW =
  "This live spec has no window, so the newest 30 seconds of sound are used. Write data.source.window to choose.";

test("listen_live_a_spec_without_a_window_is_said_once_and_shown_beside_its_stream", async ({
  page,
}) => {
  await openProject(page, "C:/work/live-no-window.sonarithm");
  await connect(page, "ws://localhost:9000");
  await connect(page, URL);
  await expect(listenLive(page)).toBeFocused();
  await mock(page, "arrive", "s2", rows(), 9);
  await page.keyboard.press("Enter");
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "true");
  const shown = `Notice: SNR-SPEC-049: ${NO_WINDOW}`;
  await expect(stream(page)).toContainText(shown);
  // Beside the stream that is heard, and no other.
  await expect(stream(page, "ws://localhost:9000")).not.toContainText("Notice");
  // No button is described by it: it has been said, and stays as text.
  await expect(listenLive(page)).toHaveAccessibleDescription("");
  expect(await seriousViolations(page)).toEqual([]);
  // More rows change nothing; it was said once, politely, without the code.
  await mock(page, "arrive", "s2", rows(), 18);
  await page.getByRole("tab", { name: "Announcements" }).press("Enter");
  const log = page.locator('[role="log"][aria-label="Announcements"]');
  await expect(log.getByText(NO_WINDOW)).toHaveCount(1);
  await expect(log).not.toContainText("SNR-SPEC-049");
  await expect(
    page.locator('[data-announcer] [aria-live="assertive"]'),
  ).toHaveText("");
  await page.getByRole("tab", { name: "Streams" }).press("Enter");
  await expect(stream(page)).toContainText(shown);
  // It goes with the listening, and comes again with the next.
  await listenLive(page).press("Enter");
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "false");
  await expect(stream(page)).not.toContainText("Notice");
  await page.keyboard.press("Enter");
  await expect(stream(page)).toContainText(shown);
});

test("listen_live_a_window_that_fails_is_said_by_the_app_core_alone", async ({
  page,
}) => {
  await openProject(page, "C:/work/live-no-window.sonarithm");
  await connect(page, URL);
  await expect(listenLive(page)).toBeFocused();
  await mock(page, "arrive", "s1", rows(), 9);
  await page.keyboard.press("Enter");
  await expect(stream(page)).toContainText("SNR-SPEC-049");
  const reason = "The data has no field “load”.";
  await mock(page, "breakWindow", reason);
  // The newest notice replaces the one before.
  await expect(stream(page)).toContainText(
    `Notice: SNR-APP-074: A live window did not compile: ${reason}`,
  );
  await expect(stream(page)).not.toContainText("SNR-SPEC-049");
  await mock(page, "breakWindow", reason);
  await page.getByRole("tab", { name: "Announcements" }).press("Enter");
  const log = page.locator('[role="log"][aria-label="Announcements"]');
  await expect(log.getByText(reason)).toHaveCount(1);
  await expect(log).toContainText(`Live sound: ${reason}`);
  await expect(log).not.toContainText("did not compile");
});

test("listen_live_with_speech_off_a_notice_is_only_logged_and_shown", async ({
  page,
}) => {
  await openProject(page, "C:/work/live-no-window.sonarithm");
  await run(page, "speech on or off");
  await expect(polite(page)).toContainText("Speech off");
  await connect(page, URL);
  await expect(listenLive(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(stream(page)).toContainText("SNR-SPEC-049");
  await expect(polite(page)).not.toContainText("window");
  await page.getByRole("tab", { name: "Announcements" }).press("Enter");
  await expect(
    page.locator('[role="log"][aria-label="Announcements"]'),
  ).toContainText(NO_WINDOW);
});

test("listen_live_another_stream_starts_without_the_last_ones_notice", async ({
  page,
}) => {
  await openProject(page, "C:/work/live-no-window.sonarithm");
  await connect(page, URL);
  await expect(listenLive(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(stream(page)).toContainText("SNR-SPEC-049");
  const other = "ws://localhost:9000";
  await connect(page, other);
  await expect(listenLive(page, other)).toBeFocused();
  await mock(page, "arrive", "s2", rows(), 9);
  await page.keyboard.press("Enter");
  await setup(page, other)
    .getByRole("radio", { name: "Keep this project's sound settings" })
    .focus();
  await page.keyboard.press("ArrowDown");
  // The setup writes a window, so there is nothing to report.
  await setup(page, other)
    .getByRole("button", { name: "Listen live" })
    .press("Enter");
  await expect(listenLive(page, other)).toHaveAttribute("aria-pressed", "true");
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "false");
  await expect(page.getByText("SNR-SPEC-049")).toHaveCount(0);
});

test("listen_live_the_setup_says_when_its_range_leaves_values_out", async ({
  page,
}) => {
  await connect(page, URL);
  await expect(listenLive(page)).toBeFocused();
  await mock(page, "arrive", "s1", [...rows(), { t: 110, load: 900 }], 10);
  await page.keyboard.press("Enter");
  const dialog = setup(page);
  const start = dialog.getByRole("button", { name: "Listen live" });
  await expect(start).toBeFocused();
  // Read with the button that has the focus.
  const outside =
    "You will hear the range 12 to 72. The data so far goes from 12.5 to 900, and values outside the range sound at its nearest end.";
  await expect(start).toHaveAccessibleDescription(new RegExp(outside));
  expect(await seriousViolations(page)).toEqual([]);
  // A range that holds them all leaves nothing to say, and one that is too narrow does.
  await type(dialog.getByRole("textbox", { name: "Highest value" }), "900");
  await expect(dialog.getByText("You will hear the range")).toHaveCount(0);
  await type(dialog.getByRole("textbox", { name: "Lowest value" }), "20");
  await expect(start).toHaveAccessibleDescription(
    /You will hear the range 20 to 900\. The data so far goes from 12\.5 to 900/,
  );
});

test("listen_live_values_outside_the_range_are_said_by_the_app_core_and_shown", async ({
  page,
}) => {
  await connect(page, URL);
  await expect(listenLive(page)).toBeFocused();
  await mock(page, "arrive", "s1", rows(), 9);
  await page.keyboard.press("Enter");
  await setup(page).getByRole("button", { name: "Listen live" }).press("Enter");
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "true");
  await mock(page, "leaveRange");
  const range =
    "Notice: SNR-APP-103: Many values of load are below the range you hear";
  await expect(stream(page)).toContainText(range);
  // Both stay true until the listening ends, so neither takes the other's place, and a
  // window that fails takes neither.
  const lost = "Notice: SNR-APP-104: Some values from";
  await mock(page, "fallBehind");
  await expect(stream(page)).toContainText(lost);
  await expect(stream(page)).toContainText(range);
  await mock(page, "breakWindow", "The data has no field “load”.");
  await expect(stream(page)).toContainText("SNR-APP-074");
  await expect(stream(page)).toContainText(range);
  await expect(stream(page)).toContainText(lost);
  await page.getByRole("tab", { name: "Announcements" }).press("Enter");
  const log = page.locator('[role="log"][aria-label="Announcements"]');
  await expect(log.getByText("Many values of load")).toHaveCount(1);
  await expect(log.getByText("Some values from")).toHaveCount(1);
  await page.getByRole("tab", { name: "Streams" }).press("Enter");
  await listenLive(page).press("Enter");
  await expect(stream(page)).not.toContainText("Notice");
});

test("listen_live_single_notes_or_one_continuous_sound_is_chosen_by_keyboard", async ({
  page,
}) => {
  await connect(page, URL);
  await expect(listenLive(page)).toBeFocused();
  await mock(page, "arrive", "s1", rows(), 9);
  await page.keyboard.press("Enter");
  const group = setup(page).getByRole("radiogroup", { name: "Heard as" });
  const notes = group.getByRole("radio", { name: "Single notes" });
  const continuous = group.getByRole("radio", { name: "One continuous sound" });
  // It starts with what the app core would choose.
  await expect(notes).toBeChecked();
  await expect(notes).toHaveAccessibleDescription("One note for each value.");
  await expect(continuous).toHaveAccessibleDescription(
    "The pitch slides from value to value.",
  );
  expect(await seriousViolations(page)).toEqual([]);
  // One Tab stop, after the time; the arrow keys choose.
  await setup(page).getByRole("button", { name: /Time/ }).focus();
  await page.keyboard.press("Tab");
  await expect(notes).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(continuous).toBeFocused();
  await expect(continuous).toBeChecked();
  await page.keyboard.press("Tab");
  await expect(
    setup(page).getByRole("textbox", { name: "Lowest value" }),
  ).toBeFocused();
  await setup(page).getByRole("button", { name: "Listen live" }).press("Enter");
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "true");
  expect((await spec(page))?.tracks[0]?.mark).toBe("glide");
});

test("listen_live_a_fast_stream_starts_with_one_continuous_sound", async ({
  page,
}) => {
  await connect(page, URL);
  await expect(listenLive(page)).toBeFocused();
  await mock(page, "arrive", "s1", rows(40), 4);
  await page.keyboard.press("Enter");
  await expect(
    setup(page).getByRole("radio", { name: "One continuous sound" }),
  ).toBeChecked();
  // Left as it is, it reaches the spec.
  await setup(page).getByRole("button", { name: "Listen live" }).press("Enter");
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "true");
  expect((await spec(page))?.tracks[0]?.mark).toBe("glide");
});

test("listen_live_the_setup_starts_again_with_what_was_chosen", async ({
  page,
}) => {
  await connect(page, URL);
  await expect(listenLive(page)).toBeFocused();
  const both = rows().map((row, i) => ({ ...row, heat: 20 + (i % 3) }));
  await mock(page, "arrive", "s1", both, 9);
  await page.keyboard.press("Enter");
  const dialog = setup(page);
  const value = dialog.getByRole("button", { name: /Value to hear/ });
  await expect(value).toContainText("load");
  await value.press("Enter");
  await page.getByRole("option", { name: "heat" }).press("Enter");
  await dialog.getByRole("radio", { name: "Single notes" }).focus();
  await page.keyboard.press("ArrowDown");
  await dialog
    .getByRole("switch", { name: "Chime for unusual values" })
    .press("Space");
  await type(dialog.getByRole("textbox", { name: "Highest value" }), "21");
  await dialog.getByRole("button", { name: "Listen live" }).press("Enter");
  await expect(listenLive(page)).toHaveAttribute("aria-pressed", "true");
  // As the notice about the range says.
  await run(page, "Set up live listening");
  await expect(value).toContainText("heat");
  await expect(
    dialog.getByRole("radio", { name: "One continuous sound" }),
  ).toBeChecked();
  await expect(
    dialog.getByRole("switch", { name: "Chime for unusual values" }),
  ).toBeChecked();
  // The range is the data's, which is why the setup was opened.
  await expect(
    dialog.getByRole("textbox", { name: "Highest value" }),
  ).toHaveValue("22");
  await dialog.getByRole("button", { name: "Listen live" }).press("Enter");
  await expect(dialog).toHaveCount(0);
  expect((await spec(page))?.tracks[0]).toMatchObject({
    mark: "glide",
    channels: { pitch: { field: "heat", scale: { domain: [20, 22] } } },
  });
});
