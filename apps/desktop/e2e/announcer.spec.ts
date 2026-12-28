// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The announcer in the real UI with the in-memory host (B03-T04; 08 §4): app-core
// announcements reach the live regions and the log, and announcing never moves focus.
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

/** Pushes an `announcement` event as the app core would. */
async function announce(
  page: Page,
  fields: { seq: number; speech: string; display: string } & Partial<{
    assertive: boolean;
    selfVoiced: boolean;
    class: string;
    interrupt: boolean;
  }>,
): Promise<void> {
  await page.evaluate((f) => {
    const mock = Reflect.get(window, "__SONARITHM_MOCK__") as {
      emit(event: unknown): void;
    };
    mock.emit({
      event: "announcement",
      class: "navigation",
      interrupt: false,
      node: null,
      assertive: false,
      selfVoiced: false,
      muted: false,
      ticket: null,
      ...f,
    });
  }, fields);
}

const polite = (page: Page) =>
  page.locator('[data-announcer] [aria-live="polite"]');
const assertive = (page: Page) =>
  page.locator('[data-announcer] [aria-live="assertive"]');

test.beforeEach(async ({ page }) => {
  await page.goto("/e2e.html");
  await expect(
    page.getByRole("main").getByText("No dataset is open."),
  ).toBeVisible();
});

test("a11y_17_announcing_never_moves_focus", async ({ page }) => {
  await page.keyboard.press("F6");
  await page.keyboard.press("F6");
  await page.keyboard.press("F6");
  const before = await page.evaluate(() => document.activeElement?.outerHTML);
  await announce(page, {
    seq: 1,
    speech: "28.7 degrees Celsius",
    display: "28.7 °C",
  });
  await expect(polite(page)).toHaveText("28.7 degrees Celsius");
  expect(await page.evaluate(() => document.activeElement?.outerHTML)).toBe(
    before,
  );
});

// An open overlay makes the page behind it inert, and what is inert is not in the
// accessibility tree: a text in the live region alone proves nothing (F-294).
const OVERLAYS: Readonly<Record<string, (page: Page) => Promise<void>>> = {
  dialog: async (page) => {
    await openExport(page);
  },
  menu: async (page) => {
    await page.getByRole("button", { name: "File", exact: true }).focus();
    await page.keyboard.press("Enter");
    await expect(page.getByRole("menu")).toBeVisible();
  },
  list: async (page) => {
    await openExport(page);
    await page.keyboard.press("Enter");
    await expect(page.getByRole("listbox")).toBeVisible();
  },
};

async function openExport(page: Page): Promise<void> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  await page.keyboard.press(`${mac ? "Meta" : "Control"}+E`);
  await expect(
    page.getByRole("dialog").getByRole("button", { name: /Format/ }),
  ).toBeFocused();
}

for (const [overlay, open] of Object.entries(OVERLAYS)) {
  test(`a11y_17_an_announcement_is_not_hidden_behind_an_open_${overlay}`, async ({
    page,
  }) => {
    await open(page);
    for (const assertiveText of [false, true]) {
      const text = assertiveText ? "Audio device lost." : "Export finished.";
      await announce(page, {
        seq: assertiveText ? 2 : 1,
        speech: text,
        display: text,
        class: "status",
        assertive: assertiveText,
      });
      const region = assertiveText ? assertive(page) : polite(page);
      await expect(region).toHaveText(text);
      const hidden = (element: Element) =>
        element.closest('[inert], [aria-hidden="true"]') !== null;
      expect(await region.evaluate(hidden)).toBe(false);
      // The overlay does hide the page, or this would prove nothing.
      expect(await page.locator("main").evaluate(hidden)).toBe(true);
    }
  });
}

test("announcements reach the log with their display text", async ({
  page,
}) => {
  await announce(page, {
    seq: 1,
    speech: "Paused. 28.7 degrees Celsius",
    display: "Paused. 28.7 °C",
  });
  await announce(page, {
    seq: 2,
    speech: "Audio device lost.",
    display: "Audio device lost.",
    assertive: true,
  });
  await expect(assertive(page)).toHaveText("Audio device lost.");
  const log = page.getByRole("log", { name: "Announcements" });
  await expect(log.getByRole("listitem")).toHaveText([
    "Paused. 28.7 °C",
    "Audio device lost.",
  ]);
  await expect(log).toHaveAttribute("aria-live", "off");
});

test("a11y_19_self_voiced_announcements_are_logged_not_spoken", async ({
  page,
}) => {
  await announce(page, {
    seq: 1,
    speech: "Spoken by SONARITHM",
    display: "Spoken by SONARITHM",
    selfVoiced: true,
  });
  await expect(
    page.getByRole("log", { name: "Announcements" }).getByRole("listitem"),
  ).toHaveText(["Spoken by SONARITHM"]);
  await expect(polite(page)).toHaveText("");
});

test("a11y_24_a_warning_that_self_voicing_cuts_off_stays_in_the_history", async ({
  page,
}) => {
  // SONARITHM speaks both itself; the move stops the warning's speech, as a key press does
  // in a screen reader (08 §4). The words stay to be read.
  const warning = "Track t plays the mallet until the project is saved.";
  await announce(page, {
    seq: 1,
    speech: warning,
    display: warning,
    class: "status",
    selfVoiced: true,
  });
  for (const seq of [2, 3]) {
    await announce(page, {
      seq,
      speech: `${String(seq)} degrees`,
      display: `${String(seq)} °C`,
      interrupt: true,
      selfVoiced: true,
    });
  }
  await expect(
    page.getByRole("log", { name: "Announcements" }).getByRole("listitem"),
  ).toHaveText([warning, "2 °C", "3 °C"]);
});

test("a11y_17_the_native_route_tells_the_host_what_may_be_replaced", async ({
  page,
}) => {
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_NATIVE__", true);
  });
  await page.reload();
  await expect(
    page.getByRole("main").getByText("No dataset is open."),
  ).toBeVisible();
  const natives = () =>
    page.evaluate(() =>
      (
        Reflect.get(window, "__SONARITHM_MOCK__") as { natives(): string[] }
      ).natives(),
    );
  const say = async (seq: number, speech: string, fields = {}) => {
    await announce(page, { seq, speech, display: speech, ...fields });
    await expect.poll(async () => (await natives()).at(-1)).toContain(speech);
  };
  await say(1, "28.7 degrees", { interrupt: true });
  await say(2, "Export finished.", { class: "status" });
  await say(3, "Device lost.", { class: "status", assertive: true });
  expect((await natives()).map((call) => JSON.parse(call) as unknown)).toEqual([
    { text: "28.7 degrees", assertive: false, passing: true },
    { text: "Export finished.", assertive: false, passing: false },
    { text: "Device lost.", assertive: true, passing: false },
  ]);
  await expect(polite(page)).toHaveText("");
});

for (const native of [false, true]) {
  const route = native ? "native" : "live-region";
  test(`b03_t09_speech_off_silences_the_uis_own_texts_on_the_${route}_route`, async ({
    page,
  }) => {
    if (native) {
      await page.addInitScript(() => {
        Reflect.set(window, "__SONARITHM_MOCK_NATIVE__", true);
      });
    }
    await page.reload();
    await expect(
      page.getByRole("main").getByText("No dataset is open."),
    ).toBeVisible();
    // Everything a screen reader is given, by either route.
    await page.evaluate(() => {
      const heard: string[] = [];
      Reflect.set(window, "__HEARD__", heard);
      for (const region of document.querySelectorAll(
        "[data-announcer] [aria-live]",
      )) {
        new MutationObserver(() => {
          if (region.textContent !== "") heard.push(region.textContent);
        }).observe(region, { childList: true, subtree: true });
      }
    });
    const heard = async () =>
      (
        await page.evaluate(() => [
          ...(Reflect.get(window, "__HEARD__") as string[]),
          ...(
            Reflect.get(window, "__SONARITHM_MOCK__") as { natives(): string[] }
          ).natives(),
        ])
      ).join("\n");
    // By attribute: an open dialog hides the page behind it from the role query.
    const log = page.locator('[role="log"]');
    const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
    const mod = mac ? "Meta" : "Control";
    const toggleSpeech = async () => {
      await page.keyboard.press(`${mod}+Shift+P`);
      const input = page.getByRole("dialog").getByRole("searchbox");
      await expect(input).toBeFocused();
      await page.keyboard.insertText("speech on or off");
      await expect(log).toContainText("1 command");
      await page.keyboard.press("Enter");
      await expect(input).toBeHidden();
    };
    const apply = async (spec: string) => {
      const editor = page.getByRole("textbox", { name: "Spec (JSON)" });
      await editor.focus();
      // Select all is the editor's own key, by the system the browser runs on.
      await page.keyboard.press("ControlOrMeta+a");
      await page.keyboard.insertText(spec);
      await page.keyboard.press(`${mod}+Enter`);
    };
    const SPEC = '{"specVersion":"0.4","tracks":[]}';
    // Its pitch names a field the data does not have (SNR-SPEC-070).
    const BROKEN =
      '{"specVersion":"0.4","tracks":[{"id":"t","mark":"tone","channels":{"pitch":{"field":"tempx"}}}]}';
    const times = async (words: string) =>
      (await heard()).split(words).length - 1;
    const logged = (words: string) => log.getByText(words);

    await page.getByRole("tab", { name: "Spec" }).focus();
    await page.keyboard.press("Enter");
    await toggleSpeech();
    // Turning speech off is itself said.
    await expect.poll(() => times("Speech off")).toBe(1);

    // A result is written to the history, and not spoken.
    await apply(SPEC);
    await expect(logged("Spec applied.")).toHaveCount(1);
    // A failure is still spoken (INFER, OD-30), and comes after the result.
    await apply(BROKEN);
    await expect.poll(() => times("Spec applied, not compiled")).toBe(1);
    expect(await times("Spec applied.")).toBe(0);

    // The status line above the editor is its description, which a screen reader reads
    // again at each change: with speech off it is on the page only (F-238).
    const editor = page.getByRole("textbox", { name: "Spec (JSON)" });
    await expect(page.locator("#spec-summary")).toContainText("1 error");
    await expect(editor).toHaveAccessibleDescription("");
    // The error stays within reach: F8 goes to it and says it. A note is only logged.
    await editor.focus();
    await page.keyboard.press("F8");
    await expect(logged("Note, line")).toHaveCount(1);
    await page.keyboard.press("F8");
    await expect.poll(() => times("Error, line")).toBe(1);
    expect(await times("Note, line")).toBe(0);

    // Turning speech on is said, and results are spoken again.
    await toggleSpeech();
    await expect.poll(() => times("Speech on")).toBe(1);
    await apply(SPEC);
    await expect(logged("Spec applied.")).toHaveCount(2);
    await expect.poll(() => times("Spec applied.")).toBe(1);
    await expect(editor).toHaveAccessibleDescription(/\S/);
  });
}
