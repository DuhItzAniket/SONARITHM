// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The focused control stays in view when the text or the window changes size (F-248; A11Y-05,
// WCAG 2.4.7, 2.4.11), in every region and in a dialog. Nothing moves that is still in view,
// or that the person has scrolled away from.
import type { Locator, Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

/** Wide, also with the text at 150 %, so that no side region becomes a rail. */
const START = { width: 1920, height: 900 };

const setText = (page: Page, percent: number) =>
  page.evaluate(
    (size) => {
      document.documentElement.style.fontSize = size;
    },
    `${String(percent)}%`,
  );

const CHANGES: readonly {
  readonly name: string;
  /** Where it starts from, if not from {@link START}. */
  readonly from?: { readonly width: number; readonly height: number };
  readonly make: (page: Page) => Promise<void>;
}[] = [
  { name: "150 % text", make: (page) => setText(page, 150) },
  {
    // Narrow, which shows the region that has the focus.
    name: "200 % text",
    from: { width: 1440, height: 900 },
    make: (page) => setText(page, 200),
  },
  {
    name: "a low window",
    make: (page) => page.setViewportSize({ width: 1920, height: 480 }),
  },
  {
    name: "a small window",
    make: (page) => page.setViewportSize({ width: 640, height: 480 }),
  },
];

const inspector = (page: Page) =>
  page.getByRole("complementary", { name: "Inspector" });

async function openTab(page: Page, name: string) {
  const tab = page.getByRole("tab", { name, exact: true });
  await tab.focus();
  await page.keyboard.press("Enter");
  await expect(tab).toHaveAttribute("aria-selected", "true");
}

async function openSection(page: Page, name: RegExp) {
  const section = inspector(page).getByRole("button", { name }).first();
  await section.focus();
  await page.keyboard.press("Enter");
  await expect(section).toHaveAttribute("aria-expanded", "true");
}

async function openPreferences(page: Page) {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  await page.keyboard.press(`${mac ? "Meta" : "Control"}+Shift+P`);
  await expect(
    page.getByRole("dialog", { name: "Command palette" }),
  ).toBeVisible();
  await page.keyboard.type("Preferences");
  await page.keyboard.press("Enter");
  const shown = page.getByRole("dialog", { name: "Preferences" });
  await expect(shown).toBeVisible();
  return shown;
}

/** A control to focus, and what of it is to be seen if that is another element. */
interface Focused {
  readonly control: Locator;
  readonly shown?: Locator;
}

const CONTROLS: readonly {
  readonly name: string;
  readonly find: (page: Page) => Promise<Focused>;
}[] = [
  {
    name: "a button of the Project region",
    find: (page) =>
      Promise.resolve({
        control: page
          .getByRole("navigation", { name: "Project" })
          .getByRole("button", { name: "Close Readings" }),
      }),
  },
  {
    name: "a field of the Inspector",
    find: async (page) => {
      await openSection(page, /^Mapping/);
      return { control: inspector(page).getByRole("spinbutton").nth(1) };
    },
  },
  {
    // Its input is hidden; the label with its mark is what is seen.
    name: "a radio button of the Inspector",
    find: async (page) => {
      await openSection(page, /^Mode/);
      const control = inspector(page).getByRole("radio", {
        name: "Presentation",
      });
      return {
        control,
        shown: control.locator("xpath=ancestor::label"),
      };
    },
  },
  {
    name: "a field of the Points tab",
    find: async (page) => {
      await openTab(page, "Points");
      return { control: page.getByRole("textbox", { name: "Export to" }) };
    },
  },
  {
    name: "a cell of the data table",
    find: async (page) => {
      await openTab(page, "Table");
      return {
        control: page
          .getByRole("grid", { name: "Rows of Readings" })
          .locator('[aria-rowindex="8"] [role="rowheader"]'),
      };
    },
  },
  {
    name: "a tab of the Status region",
    find: (page) =>
      Promise.resolve({
        control: page
          .getByRole("contentinfo")
          .getByRole("tab", { name: "Announcements" }),
      }),
  },
  {
    name: "a button of the top bar",
    find: (page) =>
      Promise.resolve({
        control: page
          .getByRole("banner")
          .getByRole("button", { name: /^Speed/ }),
      }),
  },
  {
    name: "the last button of a long dialog",
    find: async (page) => ({
      control: (await openPreferences(page)).getByRole("button").last(),
    }),
  },
];

/** Whether all of an element is inside the window and every region that scrolls around it. */
const whole = (shown: Locator) =>
  shown.evaluate((el) => {
    const at = el.getBoundingClientRect();
    const inside = (top: number, bottom: number, left: number, right: number) =>
      at.top >= top - 1 &&
      at.bottom <= bottom + 1 &&
      at.left >= left - 1 &&
      at.right <= right + 1;
    if (!inside(0, innerHeight, 0, innerWidth)) return false;
    for (
      let region = el.parentElement;
      region !== null && region !== document.documentElement;
      region = region.parentElement
    ) {
      if (getComputedStyle(region).overflowY === "visible") continue;
      const box = region.getBoundingClientRect();
      if (!inside(box.top, box.bottom, box.left, box.right)) return false;
    }
    return true;
  });

/** Where a control is, and every area around it with its place and how it is scrolled. */
const picture = (shown: Locator) =>
  shown.evaluate((el) => {
    const place = (of: Element) => {
      const { top, bottom, left, right } = of.getBoundingClientRect();
      const [t, b, l, r] = [top, bottom, left, right].map((n) => n.toFixed(1));
      return `top ${t ?? ""}, bottom ${b ?? ""}, left ${l ?? ""}, right ${r ?? ""}`;
    };
    const lines = [
      `window: ${String(innerWidth)} by ${String(innerHeight)}, scrolled to ${String(scrollY)}, text ${getComputedStyle(document.documentElement).fontSize}`,
      `control: ${place(el)}`,
    ];
    for (
      let area = el.parentElement;
      area !== null;
      area = area.parentElement
    ) {
      const scrolls = area.scrollHeight > area.clientHeight;
      if (!scrolls && getComputedStyle(area).overflowY === "visible") continue;
      lines.push(
        `${area.tagName.toLowerCase()} ${area.getAttribute("role") ?? ""}: ${place(area)}, scrolled to ${String(area.scrollTop)} of ${String(area.scrollHeight)}, ${String(area.clientHeight)} high`,
      );
    }
    return lines.join("\n  ");
  });

/**
 * Expects a control to be in view, now or within a second. The app puts it back in the first
 * frame that is drawn after a change, and no frame is drawn without it, which has a test of its
 * own. On a new machine in CI that frame can take WebKit longer than {@link settled} waits, and
 * nothing else is drawn meanwhile (F-353).
 *
 * If it is not back by then, the failure says where everything is, and whether the control comes
 * back later: too late is another fault than never.
 */
async function expectInView(shown: Locator, when: string): Promise<void> {
  const until = Date.now() + 1000;
  while (!(await whole(shown)) && Date.now() < until) {
    await shown.page().waitForTimeout(50);
  }
  if (await whole(shown)) return;
  const now = await picture(shown);
  await shown.page().waitForTimeout(1500);
  const back = await whole(shown);
  expect
    .soft(
      false,
      `${when}: out of view\n  ${now}\n1.5 s later: ${back ? "back in view" : "still out of view"}\n  ${await picture(shown)}`,
    )
    .toBe(true);
}

/** The change has been followed to its end, and a browser that scrolls slowly has too. */
const settled = (page: Page) => page.waitForTimeout(600);

async function start(page: Page, from = START) {
  await page.setViewportSize(from);
  await page.goto("/e2e.html");
  await expect(
    page.getByRole("application", { name: /^Chart explorer/ }),
  ).toBeVisible();
}

/** Gives a control the focus and waits until it is seen, as it is once a person uses it. */
async function focusOn(page: Page, { control, shown = control }: Focused) {
  await control.focus();
  await expect.poll(() => whole(shown)).toBe(true);
  // The page is told what is in view a frame after that.
  await page.waitForTimeout(100);
  return shown;
}

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", {
      rows: 60,
      chart: true,
    });
    Reflect.set(window, "__SONARITHM_MOCK_COMPILED__", true);
  });
});

for (const { name, find } of CONTROLS) {
  test(`a11y_05_a_change_of_size_keeps_the_focus_in_view: ${name}`, async ({
    page,
  }) => {
    test.slow();
    for (const change of CHANGES) {
      await start(page, change.from);
      const focused = await find(page);
      const shown = await focusOn(page, focused);
      await change.make(page);
      await settled(page);
      await expect(focused.control, change.name).toBeFocused();
      await expectInView(shown, change.name);
      // And back again.
      await page.setViewportSize(change.from ?? START);
      await setText(page, 100);
      await settled(page);
      await expect(focused.control, `${change.name}, back`).toBeFocused();
      await expectInView(shown, `${change.name}, back`);
    }
  });
}

/**
 * Holds back what the page is told about what is in view, as a machine does that takes long to
 * draw a frame.
 */
const drawSlowly = (page: Page) =>
  page.addInitScript(() => {
    const Real = window.IntersectionObserver;
    window.IntersectionObserver = class extends Real {
      constructor(
        tell: IntersectionObserverCallback,
        options?: IntersectionObserverInit,
      ) {
        super((entries, observer) => {
          setTimeout(() => {
            tell(entries, observer);
          }, 2000);
        }, options);
      }
    };
  });

test("a11y_05_a_change_right_after_the_focus_keeps_it_in_view", async ({
  page,
}) => {
  test.slow();
  await drawSlowly(page);
  for (const change of CHANGES) {
    await start(page, change.from);
    const button = (await openPreferences(page)).getByRole("button").last();
    await button.focus();
    await change.make(page);
    await settled(page);
    await expect(button, change.name).toBeFocused();
    await expectInView(button, change.name);
  }
});

test("a11y_05_a_control_that_is_brought_into_view_a_frame_after_the_focus_is_kept", async ({
  page,
}) => {
  // On a new machine in CI, WebKit drew a frame between the focus and its own scroll to the
  // control, and no other one before the change (F-353).
  await start(page);
  const button = (await openPreferences(page)).getByRole("button").last();
  await button.evaluate(async (el) => {
    const frame = () => new Promise((done) => requestAnimationFrame(done));
    el.focus({ preventScroll: true });
    for (let i = 0; i < 4; i++) await frame();
    el.scrollIntoView({ block: "nearest" });
    document.documentElement.style.fontSize = "150%";
  });
  await settled(page);
  await expect(button).toBeFocused();
  await expectInView(button, "150 % text");
  await setText(page, 100);
  await settled(page);
  await expectInView(button, "150 % text, back");
});

test("a11y_05_no_frame_is_drawn_without_the_focused_control", async ({
  page,
}) => {
  await start(page);
  const button = (await openPreferences(page)).getByRole("button").last();
  await focusOn(page, { control: button });
  for (const size of ["150%", "100%", "200%"]) {
    // The frame after the change, before the app has had its turn in it, is what was drawn.
    const below = await button.evaluate(async (el, text) => {
      const frame = () => new Promise((done) => requestAnimationFrame(done));
      document.documentElement.style.fontSize = text;
      await frame();
      await frame();
      const dialog = el.closest('[role="dialog"]')?.getBoundingClientRect();
      return el.getBoundingClientRect().bottom - (dialog?.bottom ?? 0);
    }, size);
    expect.soft(below, size).toBeLessThanOrEqual(1);
    await settled(page);
  }
});

test("a11y_05_a_control_scrolled_away_from_right_after_the_focus_is_left_there", async ({
  page,
}) => {
  await drawSlowly(page);
  await start(page);
  await openSection(page, /^Mapping/);
  await openSection(page, /^Context cues/);
  const field = inspector(page).getByRole("spinbutton").first();
  await scroller(page).hover();
  await field.focus();
  await page.mouse.wheel(0, 3000);
  await expect.poll(() => whole(field)).toBe(false);
  await setText(page, 125);
  await settled(page);
  await expect(field).toBeFocused();
  expect(await whole(field)).toBe(false);
});

test("a11y_05_a_change_of_size_keeps_the_caret_of_the_editor_in_view", async ({
  page,
}) => {
  test.slow();
  for (const change of CHANGES) {
    await start(page, change.from);
    await openTab(page, "Spec");
    const editor = page.getByRole("textbox", { name: "Spec (JSON)" });
    await editor.focus();
    await page.keyboard.insertText("\n".repeat(60));
    await page.keyboard.insertText("the caret");
    const line = editor.locator(".cm-line").filter({ hasText: "the caret" });
    await expect.poll(() => whole(line)).toBe(true);
    await page.waitForTimeout(100);
    await change.make(page);
    await settled(page);
    await expect(editor, change.name).toBeFocused();
    await expect(line, change.name).toHaveCount(1);
    await expectInView(line, change.name);
  }
});

for (const { name, percent } of [
  { name: "100 % text", percent: 100 },
  { name: "200 % text", percent: 200 },
]) {
  test(`a11y_05_the_editor_shows_its_caret_when_it_gets_the_focus_back: ${name}`, async ({
    page,
  }) => {
    await start(page, { width: 1280, height: 800 });
    await setText(page, percent);
    await openTab(page, "Spec");
    const editor = page.getByRole("textbox", { name: "Spec (JSON)" });
    await editor.focus();
    await page.keyboard.insertText("\n".repeat(150));
    await page.keyboard.insertText("the caret");
    const line = editor.locator(".cm-line").filter({ hasText: "the caret" });
    await expect.poll(() => whole(line)).toBe(true);
    // To another region and back, then to the tabs and back.
    await page.keyboard.press("F6");
    // Narrow shows that region instead, so the editor is not only without the focus.
    await expect(page.locator(".cm-content:focus")).toHaveCount(0);
    await page.keyboard.press("Shift+F6");
    await expect(editor).toBeFocused();
    await settled(page);
    expect.soft(await whole(line), "F6").toBe(true);
    await page.getByRole("tab", { name: "Spec", exact: true }).focus();
    await settled(page);
    await page.keyboard.press("Tab");
    await expect(editor).toBeFocused();
    await settled(page);
    expect.soft(await whole(line), "Tab").toBe(true);
  });
}

test("a11y_05_the_editor_moves_nothing_once_the_focus_has_gone_on", async ({
  page,
}) => {
  // As with Tab held down: the focus is in the editor for a frame, and then on a button above
  // it, in a region that is lower than the two together.
  await start(page, { width: 640, height: 480 });
  await setText(page, 200);
  await openTab(page, "Spec");
  const editor = page.getByRole("textbox", { name: "Spec (JSON)" });
  await editor.focus();
  await page.keyboard.insertText("\n".repeat(150));
  await page.keyboard.insertText("the caret");
  await settled(page);
  const button = page.getByRole("main").getByRole("tab", { name: "Plot" });
  for (const frames of [1, 2, 3]) {
    await button.focus();
    await settled(page);
    await editor.evaluate(async (el, count) => {
      el.focus();
      for (let i = 0; i < count; i++) {
        await new Promise((done) => requestAnimationFrame(done));
      }
      document.querySelector<HTMLElement>('main [role="tab"]')?.focus();
    }, frames);
    await expect(page.locator('main [role="tab"]:focus')).toHaveCount(1);
    await settled(page);
    expect
      .soft(
        await whole(page.locator('main [role="tab"]:focus')),
        `after ${String(frames)} frames`,
      )
      .toBe(true);
  }
});

test("a11y_05_a_press_in_the_editor_does_not_move_its_text", async ({
  page,
}) => {
  await start(page, { width: 1280, height: 800 });
  await openTab(page, "Spec");
  const editor = page.getByRole("textbox", { name: "Spec (JSON)" });
  await editor.focus();
  await page.keyboard.insertText("\n".repeat(150));
  await page.keyboard.insertText("the caret");
  const line = editor.locator(".cm-line").filter({ hasText: "the caret" });
  await expect.poll(() => whole(line)).toBe(true);
  await page.getByRole("tab", { name: "Spec", exact: true }).focus();
  // The person scrolls up and presses on a line that the upper edge cuts in half.
  const text = editor.locator("xpath=..");
  await text.evaluate((el) => {
    const line = el.querySelector(".cm-line")?.getBoundingClientRect().height;
    el.scrollTop = 20.5 * (line ?? 0);
  });
  await settled(page);
  const before = await text.evaluate((el) => el.scrollTop);
  const box = await text.boundingBox();
  await page.mouse.move((box?.x ?? 0) + 120, (box?.y ?? 0) + 4);
  await page.mouse.down();
  await expect(editor).toBeFocused();
  await settled(page);
  expect(await text.evaluate((el) => el.scrollTop)).toBe(before);
  await page.mouse.up();
});

/** The part of the Inspector that scrolls. */
const scroller = (page: Page) =>
  inspector(page)
    .getByRole("heading", { name: "Inspector" })
    .locator("xpath=..");
const scrolledTo = (page: Page) =>
  scroller(page).evaluate((el) => el.scrollTop);

test("a11y_05_a_control_the_person_scrolled_away_from_is_left_there", async ({
  page,
}) => {
  await start(page);
  await openSection(page, /^Mapping/);
  await openSection(page, /^Context cues/);
  const field = inspector(page).getByRole("spinbutton").first();
  await focusOn(page, { control: field });
  await scroller(page).hover();
  await page.mouse.wheel(0, 3000);
  await expect.poll(() => whole(field)).toBe(false);
  await settled(page);
  const before = await scrolledTo(page);
  expect(before).toBeGreaterThan(0);
  await page.setViewportSize({ width: 1920, height: 700 });
  await settled(page);
  await expect(field).toBeFocused();
  expect(await scrolledTo(page)).toBe(before);
  await setText(page, 125);
  await settled(page);
  await expect(field).toBeFocused();
  expect(await whole(field)).toBe(false);
});

test("a11y_05_a_control_that_is_still_in_view_does_not_move", async ({
  page,
}) => {
  await start(page, { width: 1920, height: 600 });
  await openSection(page, /^Mapping/);
  await openSection(page, /^Context cues/);
  const field = inspector(page).getByRole("spinbutton").first();
  await focusOn(page, { control: field });
  // Scrolled by hand until the field is just in view, closer to the edge than a browser puts
  // what it scrolls to.
  const fromTheTop = () =>
    field.evaluate((el) => {
      const region = el.closest("[data-region]")?.querySelector("h2");
      const box = region?.parentElement?.getBoundingClientRect();
      return el.getBoundingClientRect().top - (box?.top ?? 0);
    });
  const above = await fromTheTop();
  await scroller(page).evaluate((el, by) => {
    el.scrollTop += by;
  }, above - 3);
  expect(await fromTheTop()).toBeCloseTo(3, 0);
  await expect.poll(() => whole(field)).toBe(true);
  await page.waitForTimeout(100);
  const before = await scrolledTo(page);
  expect(before).toBeGreaterThan(0);
  for (const height of [580, 560, 640]) {
    await page.setViewportSize({ width: 1920, height });
    await settled(page);
    expect(await whole(field)).toBe(true);
    expect(await scrolledTo(page), `${String(height)} px high`).toBe(before);
  }
});

// With a wheel, and as a tool such as voice control scrolls, which sends no event of its own.
for (const by of ["wheel", "tool"] as const) {
  test(`a11y_05_a_scroll_on_purpose_ends_the_keeping_in_view_by_${by}`, async ({
    page,
  }) => {
    await start(page);
    await openSection(page, /^Mapping/);
    await openSection(page, /^Context cues/);
    const field = inspector(page).getByRole("spinbutton").nth(1);
    await focusOn(page, { control: field });
    // It scrolls twelve frames after the text has grown, while the change is still followed.
    await scroller(page).evaluate(async (el, how) => {
      const frames = async (count: number) => {
        for (let i = 0; i < count; i++) {
          await new Promise((done) => requestAnimationFrame(done));
        }
      };
      document.documentElement.style.fontSize = "150%";
      await frames(12);
      if (how === "wheel") {
        el.dispatchEvent(
          new WheelEvent("wheel", { deltaY: 900, bubbles: true }),
        );
      }
      el.scrollTop = el.scrollHeight;
      await frames(40);
    }, by);
    await expect(field).toBeFocused();
    expect(await whole(field)).toBe(false);
  });
}

test("a11y_05_a_window_made_smaller_step_by_step_keeps_the_focus_in_view", async ({
  page,
}) => {
  await start(page);
  await openTab(page, "Points");
  const field = page.getByRole("textbox", { name: "Export to" });
  await focusOn(page, { control: field });
  for (let height = 860; height >= 480; height -= 40) {
    await page.setViewportSize({ width: 1920, height });
  }
  await settled(page);
  await expect(field).toBeFocused();
  expect(await whole(field)).toBe(true);
});
