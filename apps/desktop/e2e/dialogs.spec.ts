// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// What every modal dialog owes its reader, whatever is in it (F-236): it fits the window
// with nothing cut off sideways (WCAG 1.4.10, A11Y-25), down to 320 CSS px and with the
// text at 200 %, and the focus starts on its first control, not on the dialog itself.
import type { Locator, Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

/** Window sizes in CSS px: the one the fault was seen at, then down to 400 % of 1280. */
const SIZES = [
  { width: 1457, height: 860 },
  { width: 1100, height: 700 },
  { width: 800, height: 600 },
  { width: 480, height: 640 },
  { width: 320, height: 512 },
] as const;

/** The sizes also checked with the text at 200 % (WCAG 1.4.4). */
const LARGE_TEXT = [
  { width: 1457, height: 860 },
  { width: 1100, height: 700 },
  { width: 800, height: 600 },
] as const;

async function press(page: Page, key: string): Promise<void> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  await page.keyboard.press(`${mac ? "Meta" : "Control"}+${key}`);
}

/** Runs a palette command by its name. */
async function run(page: Page, command: string): Promise<void> {
  await press(page, "Shift+P");
  await expect(
    page.getByRole("dialog", { name: "Command palette" }),
  ).toBeVisible();
  await page.keyboard.type(command);
  await page.keyboard.press("Enter");
}

const dialog = (page: Page, name: string | RegExp) =>
  page.getByRole("dialog", { name });
const alert = (page: Page, name: string | RegExp) =>
  page.getByRole("alertdialog", { name });

/** Opens the file at `path` with "Open…". */
async function openFile(page: Page, path: string): Promise<void> {
  await press(page, "O");
  const field = dialog(page, "Open a project, data or chart file").getByRole(
    "textbox",
    { name: "File" },
  );
  await expect(field).toBeFocused();
  await page.keyboard.insertText(path);
  await page.keyboard.press("Enter");
}

/** Sets a spec that nothing has saved, through the Spec tab. */
async function makeWork(page: Page): Promise<void> {
  await page.getByRole("tab", { name: "Spec" }).focus();
  await page.keyboard.press("Enter");
  const editor = page.getByRole("textbox", { name: "Spec (JSON)" });
  await editor.focus();
  await page.keyboard.insertText('{"specVersion":"0.4","tracks":[]}');
  await press(page, "Enter");
  await expect(page.getByRole("navigation", { name: "Project" })).toContainText(
    "Unsaved changes",
  );
}

/** A project whose name is one long word, as file names often are. */
const LONG = `C:/work/${"rainfall_station_7_".repeat(5)}unavailable.sonarithm`;

interface Case {
  readonly name: string;
  /** What the page is given before it loads. */
  readonly rows?: number;
  readonly existing?: readonly string[];
  readonly recovery?: boolean;
  /** Opens the dialog and returns it. */
  readonly open: (page: Page) => Promise<Locator>;
  /** The control the focus starts on; `null` for a dialog that is only read. */
  readonly first: ((dialog: Locator) => Locator) | null;
}

const button = (name: string | RegExp) => (scope: Locator) =>
  scope.getByRole("button", { name, exact: true });
const textbox = (name: string) => (scope: Locator) =>
  scope.getByRole("textbox", { name, exact: true });

const CASES: readonly Case[] = [
  {
    name: "open",
    open: async (page) => {
      await press(page, "O");
      return dialog(page, "Open a project, data or chart file");
    },
    first: textbox("File"),
  },
  {
    name: "save as, with data",
    open: async (page) => {
      await openFile(page, "C:/data/temps.csv");
      await makeWork(page);
      await press(page, "S");
      return dialog(page, "Save the project as");
    },
    first: (scope) => scope.getByRole("radio", { name: "Include the data" }),
  },
  {
    name: "save as, without data",
    open: async (page) => {
      await makeWork(page);
      await press(page, "S");
      return dialog(page, "Save the project as");
    },
    first: button("Choose where to save…"),
  },
  {
    name: "replace a project",
    existing: ["taken.sonarithm"],
    open: async (page) => {
      await makeWork(page);
      await press(page, "S");
      const field = dialog(page, "Save the project as").getByRole("textbox", {
        name: "File",
      });
      await field.fill("C:/work/taken");
      await field.press("Enter");
      return alert(page, "taken.sonarithm already exists. Replace it?");
    },
    first: button("Cancel"),
  },
  {
    name: "data choice",
    open: async (page) => {
      await makeWork(page);
      await press(page, "S");
      const field = dialog(page, "Save the project as").getByRole("textbox", {
        name: "File",
      });
      await field.fill("C:/work/first");
      await field.press("Enter");
      await openFile(page, "C:/data/temps.csv");
      await expect(
        page.getByRole("navigation", { name: "Project" }),
      ).toContainText("Unsaved changes");
      await press(page, "S");
      return dialog(page, /first\.sonarithm/);
    },
    first: (scope) => scope.getByRole("radio", { name: "Include the data" }),
  },
  {
    name: "unsaved changes",
    open: async (page) => {
      await openFile(page, LONG);
      await expect(
        page.getByRole("button", { name: "Check and relink this file" }),
      ).toBeVisible();
      await page.getByRole("tab", { name: "Spec" }).focus();
      await page.keyboard.press("Enter");
      await page.getByRole("textbox", { name: "Spec (JSON)" }).focus();
      await page.keyboard.type(" ");
      await press(page, "Enter");
      await expect(
        page.getByRole("navigation", { name: "Project" }),
      ).toContainText("Unsaved changes");
      await press(page, "N");
      return alert(page, /^Save the changes to rainfall_station_7_/);
    },
    first: button("Cancel"),
  },
  {
    name: "relink",
    open: async (page) => {
      await openFile(page, LONG);
      await page
        .getByRole("button", { name: "Check and relink this file" })
        .press("Enter");
      return alert(page, "Relink sensor.csv?");
    },
    first: button("Cancel"),
  },
  {
    name: "pick a file to relink",
    open: async (page) => {
      await openFile(page, LONG);
      await expect(
        page.getByRole("button", { name: "Check and relink this file" }),
      ).toBeVisible();
      await run(page, "Check and relink linked data");
      return dialog(page, "Check and relink linked data");
    },
    first: (scope) => scope.getByRole("row", { name: "sensor.csv" }),
  },
  {
    name: "recent projects",
    open: async (page) => {
      await openFile(page, LONG);
      await expect(
        page.getByRole("button", { name: "Check and relink this file" }),
      ).toBeVisible();
      await run(page, "Open a recent project");
      return dialog(page, "Open a recent project");
    },
    first: (scope) => scope.getByRole("row").first(),
  },
  {
    name: "no recent project",
    open: async (page) => {
      await run(page, "Open a recent project");
      return dialog(page, "Open a recent project");
    },
    first: button("Cancel"),
  },
  {
    name: "discard recovered work",
    recovery: true,
    open: async (page) => {
      await page
        .getByRole("button", { name: "Discard all recovered work…" })
        .press("Enter");
      return alert(page, "Discard the recovered work?");
    },
    first: button("Cancel"),
  },
  {
    name: "close open data",
    open: async (page) => {
      await openFile(page, "C:/work/Rainfall.sonarithm");
      await page
        .getByRole("button", { name: "Close temps.csv", exact: true })
        .press("Enter");
      return alert(page, "Close temps.csv?");
    },
    first: button("Cancel"),
  },
  {
    name: "nothing to hear",
    open: async (page) => {
      await run(page, "Choose what to hear");
      return dialog(page, "Choose what to hear");
    },
    first: button("Close"),
  },
  {
    name: "choose what to hear",
    rows: 36,
    open: async (page) => {
      await run(page, "Choose what to hear");
      return dialog(page, "Choose what to hear");
    },
    first: button("Make the sound"),
  },
  {
    name: "command palette",
    open: async (page) => {
      await press(page, "Shift+P");
      return dialog(page, "Command palette");
    },
    first: (scope) => scope.getByRole("searchbox"),
  },
  {
    // Read from the top; its only control, Close, comes after everything it says.
    name: "keyboard reference",
    open: async (page) => {
      await run(page, "Keyboard shortcuts here");
      return dialog(page, "Keyboard shortcuts");
    },
    first: null,
  },
  {
    // As the reference: the focus is on the dialog itself.
    name: "help",
    open: async (page) => {
      await run(page, "Help for the chart explorer");
      return dialog(page, "Help: Chart explorer");
    },
    first: null,
  },
  {
    name: "preferences",
    open: async (page) => {
      await run(page, "Preferences");
      const shown = dialog(page, "Preferences");
      await expect(shown.getByRole("table")).toBeVisible();
      return shown;
    },
    first: (scope) => scope.getByRole("button", { name: /Output device/ }),
  },
  {
    name: "change a key",
    open: async (page) => {
      await run(page, "Preferences");
      await dialog(page, "Preferences")
        .getByRole("button", {
          name: "Change keys for Show the command palette",
        })
        .press("Enter");
      return dialog(page, /command palette/);
    },
    first: (scope) => scope.getByRole("textbox"),
  },
  {
    name: "export",
    open: async (page) => {
      await press(page, "e");
      return dialog(page, "Export audio");
    },
    first: (scope) => scope.getByRole("button", { name: /Format/ }),
  },
  {
    name: "new function",
    open: async (page) => {
      await run(page, "New function");
      return dialog(page, "New function");
    },
    first: textbox("Expression in x"),
  },
  {
    name: "connect to a stream",
    open: async (page) => {
      await run(page, "Connect to a live stream");
      return dialog(page, "Connect to a live stream");
    },
    first: (scope) => scope.getByRole("button", { name: /Source/ }),
  },
  {
    name: "stream consent",
    open: async (page) => {
      await run(page, "Connect to a live stream");
      const field = dialog(page, "Connect to a live stream").getByRole(
        "textbox",
        { name: "Address" },
      );
      await field.fill(`ws://localhost:8080/${"station_7_".repeat(12)}`);
      await field.press("Enter");
      return alert(page, "Connect to this source?");
    },
    first: button("Cancel"),
  },
  {
    name: "chart image",
    open: async (page) => {
      await run(page, "Open chart image");
      return dialog(page, "Open chart image");
    },
    first: textbox("Chart image file"),
  },
  {
    name: "calibrate a chart image",
    open: async (page) => {
      await run(page, "Open chart image");
      const field = page.getByRole("textbox", { name: "Chart image file" });
      await expect(field).toBeFocused();
      await page.keyboard.insertText("C:/charts/rain.png");
      await page.keyboard.press("Enter");
      return dialog(page, "Calibrate rain.png");
    },
    first: (scope) => scope.getByRole("slider").first(),
  },
  {
    name: "go to row",
    rows: 1_000_000,
    open: async (page) => {
      await page.getByRole("tab", { name: "Table" }).press("Enter");
      await expect(page.getByRole("grid")).toBeVisible();
      await run(page, "Go to row");
      return dialog(page, "Go to row");
    },
    first: (scope) => scope.getByRole("textbox"),
  },
  {
    name: "go to an x value",
    rows: 36,
    open: async (page) => {
      await page.getByRole("application", { name: /^Chart explorer/ }).focus();
      await page.keyboard.press("g");
      return page.getByRole("dialog");
    },
    first: (scope) => scope.getByRole("textbox"),
  },
  {
    name: "go to a time",
    open: async (page) => {
      await page.evaluate(() => {
        (
          Reflect.get(window, "__SONARITHM_MOCK__") as {
            loadScore(durationS: number): void;
          }
        ).loadScore(4);
      });
      const goTo = page.getByRole("button", { name: "Go to time…" });
      await expect(goTo).toBeEnabled();
      await goTo.press("Enter");
      return dialog(page, "Go to a time");
    },
    first: textbox("Time"),
  },
];

async function start(
  page: Page,
  given: Pick<Case, "rows" | "existing" | "recovery">,
): Promise<void> {
  await page.addInitScript(
    ({ rows, existing, recovery }) => {
      if (rows !== undefined) {
        Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows });
      }
      Reflect.set(window, "__SONARITHM_MOCK_EXISTING__", existing);
      if (recovery) {
        Reflect.set(window, "__SONARITHM_MOCK_RECOVERY__", [
          { id: 7, modifiedS: 1_760_000_000 },
          { id: 3, modifiedS: 1_759_900_000 },
        ]);
      }
    },
    {
      rows: given.rows,
      existing: given.existing ?? [],
      recovery: given.recovery ?? false,
    },
  );
  await page.goto("/e2e.html");
  await expect(
    given.rows === undefined
      ? page
          .getByRole("tabpanel", { name: "Plot" })
          .locator('[data-state="ready"]')
      : page.getByRole("application", { name: /^Chart explorer/ }),
  ).toBeVisible();
}

/** The app as it starts. */
const PLAIN: Pick<Case, "rows" | "existing" | "recovery"> = {};

/** What of the dialog does not fit, in words; empty when all of it does. */
const misfits = (shown: Locator) =>
  shown.evaluate((element) => {
    const found: string[] = [];
    const box = element.getBoundingClientRect();
    const { innerWidth, innerHeight } = window;
    if (element.scrollWidth > element.clientWidth) {
      found.push(
        `scrolls sideways: ${String(element.scrollWidth)} in ${String(element.clientWidth)}`,
      );
    }
    if (
      box.left < 0 ||
      box.right > innerWidth ||
      box.top < 0 ||
      box.bottom > innerHeight
    ) {
      found.push("is not inside the window");
    }
    for (const control of element.querySelectorAll("button, input")) {
      // An input that is only there for assistive technology, with its mark drawn beside
      // it, sits in a clipped box of one pixel.
      if (control.closest('[style*="clip-path"]') !== null) continue;
      const { left, right } = control.getBoundingClientRect();
      if (left < box.left || right > box.right) {
        found.push(
          `cuts off ${control.tagName} "${control.getAttribute("aria-label") ?? control.textContent}"`,
        );
      }
    }
    return found;
  });

for (const given of CASES) {
  test(`a11y_25_nothing_is_cut_off_sideways: ${given.name}`, async ({
    page,
  }) => {
    await start(page, given);
    const shown = await given.open(page);
    await expect(shown).toBeVisible();
    for (const size of SIZES) {
      await page.setViewportSize(size);
      expect
        .soft(await misfits(shown), `${String(size.width)} px wide`)
        .toEqual([]);
    }
    await page.setViewportSize(LARGE_TEXT[0]);
    // Every size is in rem, so this is what larger text does to the layout.
    await page.addStyleTag({ content: ":root { font-size: 200%; }" });
    for (const size of LARGE_TEXT) {
      await page.setViewportSize(size);
      expect
        .soft(await misfits(shown), `200 % text, ${String(size.width)} px wide`)
        .toEqual([]);
    }
  });

  test(`kb_05_the_focus_starts_on_the_first_control: ${given.name}`, async ({
    page,
  }) => {
    await start(page, given);
    const shown = await given.open(page);
    await expect(shown).toBeVisible();
    await expect(
      given.first === null ? shown : given.first(shown),
    ).toBeFocused();
  });
}

/**
 * What is only shown in `shown`: the paragraphs that describe neither the dialog nor a control
 * or group in it. A screen reader reads the title, the dialog's description and the control
 * with the focus; a paragraph that is none of these is not read (F-306).
 */
const untold = (shown: Locator) =>
  shown.evaluate((element) => {
    const told = [element, ...element.querySelectorAll("[aria-describedby]")]
      .flatMap((e) => (e.getAttribute("aria-describedby") ?? "").split(/\s+/))
      .map((id) => (id === "" ? null : document.getElementById(id)));
    return [...element.querySelectorAll("p")]
      .filter((p) => p.textContent.trim() !== "")
      .filter((p) => !told.some((e) => e?.contains(p) === true))
      .map((p) => p.textContent);
  });

/** Alert dialogs whose title is all they say. */
const TITLE_ONLY = ["replace a project"];

for (const given of CASES) {
  test(`f_306_a_dialog_that_starts_on_a_button_tells_what_it_shows: ${given.name}`, async ({
    page,
  }) => {
    await start(page, given);
    const shown = await given.open(page);
    await expect(shown).toBeVisible();
    await expect(
      given.first === null ? shown : given.first(shown),
    ).toBeFocused();
    const question = (await shown.getAttribute("role")) === "alertdialog";
    const onAction = await page.evaluate(
      () =>
        document.activeElement?.tagName === "BUTTON" &&
        !document.activeElement.hasAttribute("aria-haspopup"),
    );
    // The choice about the data starts on a radio button, and is a question all the same.
    const asks = question || onAction || given.name === "data choice";
    if (asks) expect(await untold(shown)).toEqual([]);
    if (question && !TITLE_ONLY.includes(given.name)) {
      await expect(shown).toHaveAccessibleDescription(/\w+ \w+/);
    }
  });
}

test("f_306_the_question_before_a_stream_is_a_dialog_of_its_own", async ({
  page,
}) => {
  await start(page, PLAIN);
  await run(page, "Connect to a live stream");
  const form = await dialog(page, "Connect to a live stream").elementHandle();
  const field = page.getByRole("textbox", { name: "Address" });
  await field.fill("ws://localhost:8080/station");
  await field.press("Enter");
  const question = alert(page, "Connect to this source?");
  await expect(question.getByRole("button", { name: "Cancel" })).toBeFocused();
  // The focus has gone into another element, not only the text of the same one.
  expect(await form.evaluate((element) => element.isConnected)).toBe(false);
  await expect(question).toHaveAccessibleDescription(
    /a WebSocket connection to ws:\/\/localhost:8080\/station\. .*nothing is sent/,
  );
  // Cancel is the focused answer, and the focus goes back to where it was.
  await page.keyboard.press("Enter");
  await expect(question).toHaveCount(0);
  await expect
    .poll(() => page.evaluate(() => document.activeElement?.tagName))
    .not.toBe("BODY");
});

test("f_306_the_second_step_of_a_chart_image_is_a_dialog_of_its_own", async ({
  page,
}) => {
  await start(page, PLAIN);
  await run(page, "Open chart image");
  const first = await dialog(page, "Open chart image").elementHandle();
  await expect(
    page.getByRole("textbox", { name: "Chart image file" }),
  ).toBeFocused();
  await page.keyboard.insertText("C:/charts/rain.png");
  await page.keyboard.press("Enter");
  await expect(
    dialog(page, "Calibrate rain.png").getByRole("slider").first(),
  ).toBeFocused();
  expect(await first.evaluate((element) => element.isConnected)).toBe(false);
});

test("kb_05_preferences_start_on_their_first_control_each_time", async ({
  page,
}) => {
  await start(page, { ...PLAIN, rows: 36 });
  const shown = dialog(page, "Preferences");
  for (let time = 0; time < 2; time++) {
    await run(page, "Preferences");
    await expect(
      shown.getByRole("button", { name: /Output device/ }),
    ).toBeFocused();
    await page.keyboard.press("Escape");
    await expect(shown).toHaveCount(0);
  }
});

test("b05_t09_the_arrows_change_the_data_choice_at_once", async ({ page }) => {
  await start(page, PLAIN);
  await openFile(page, "C:/data/temps.csv");
  await makeWork(page);
  await press(page, "S");
  const shown = dialog(page, "Save the project as");
  await expect(
    shown.getByRole("radio", { name: "Include the data" }),
  ).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(
    shown.getByRole("radio", { name: "Link to the data files" }),
  ).toBeChecked();
});
