// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The output level in the Status region and its question in the palette (F-239; ADR-0017
// "Meter frames"; HS-02). The mock host sends frames in the app core's own bytes.
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";

interface Frame {
  readonly peak?: readonly [number, number];
  readonly limiting?: boolean;
  readonly last?: boolean;
}

interface Host {
  loadScore(durationS: number): void;
  meter(frame: Frame & { seq: number; positionS: number }): void;
  emit(event: unknown): void;
}

const NOTE: Frame = { peak: [0.2, 0.1] };
const HELD_DOWN: Frame = { peak: [0.87, 0.87], limiting: true };

const meter = (page: Page) =>
  page
    .getByRole("contentinfo")
    .getByRole("meter", { name: "Output level", exact: true });
const log = (page: Page) => page.getByRole("log").getByRole("listitem");
/** What a screen reader is given to say; the log beside it holds more than that. */
const polite = (page: Page) =>
  page.locator('[data-announcer] [aria-live="polite"]');

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    let asked = 0;
    const ask = window.requestAnimationFrame.bind(window);
    window.requestAnimationFrame = (run) => {
      asked += 1;
      return ask(run);
    };
    Reflect.set(window, "__framesAsked", () => asked);
  });
  await page.goto("/e2e.html");
  await expect(
    page.getByRole("main").getByText("No dataset is open."),
  ).toBeVisible();
});

/** Sends `frame` 30 times a second from now on, with a playhead that moves; `null` ends it. */
async function send(page: Page, frame: Frame | null): Promise<void> {
  await page.evaluate((what) => {
    const running: unknown = Reflect.get(window, "__frames");
    if (typeof running === "number") clearInterval(running);
    if (what === null) return;
    const host = Reflect.get(window, "__SONARITHM_MOCK__") as Host;
    const next = () => {
      const seq = Number(Reflect.get(window, "__seq") ?? 0) + 1;
      Reflect.set(window, "__seq", seq);
      host.meter({ ...what, seq, positionS: seq / 30 });
    };
    next();
    Reflect.set(window, "__frames", window.setInterval(next, 33));
  }, frame);
}

/** Plays a Score of a minute, with these frames. */
async function play(page: Page, frame: Frame): Promise<void> {
  await page.evaluate(() => {
    (Reflect.get(window, "__SONARITHM_MOCK__") as Host).loadScore(60);
  });
  await page.getByRole("button", { name: "Play", exact: true }).click();
  await send(page, frame);
}

async function pause(page: Page): Promise<void> {
  await page.getByRole("button", { name: "Pause", exact: true }).click();
  await send(page, null);
  await page.evaluate(() => {
    (Reflect.get(window, "__SONARITHM_MOCK__") as Host).meter({
      seq: 1,
      positionS: 0,
      last: true,
    });
  });
}

/** Runs a command from the palette, by its name. */
async function command(page: Page, typed: string, name: string): Promise<void> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  await page.keyboard.press(`${mac ? "Meta" : "Control"}+Shift+P`);
  await page.getByRole("searchbox").fill(typed);
  await expect(page.getByRole("menuitem", { name, exact: true })).toBeVisible();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog")).toHaveCount(0);
}

const ask = (page: Page) =>
  command(page, "sound goes", "Say whether sound goes out, and its level");

/** How full the bar is, as drawn. */
const bar = (page: Page) =>
  meter(page).evaluate((element) => {
    const fill = element.querySelector("[data-level-fill]");
    const track = fill?.parentElement;
    if (!fill || !track) throw new Error("no bar");
    return fill.getBoundingClientRect().width / track.clientWidth;
  });

const framesAsked = (page: Page) =>
  page.evaluate(() => (Reflect.get(window, "__framesAsked") as () => number)());

test("f_239_the_meter_says_whether_sound_goes_out_and_at_what_level", async ({
  page,
}) => {
  const level = meter(page);
  await expect(level).toHaveAttribute("aria-valuetext", "Not playing");
  await expect(level).toHaveAttribute("aria-valuenow", "-60");
  // Read on demand: neither a Tab stop nor in a live region (A11Y-17).
  await expect(level).not.toHaveAttribute("tabindex");
  expect(await level.evaluate((el) => el.closest("[aria-live], [role=log]"))) //
    .toBeNull();

  await play(page, NOTE);
  await expect(level).toHaveAttribute("aria-valuetext", "-14 decibels");
  await expect(level).toHaveAttribute("aria-valuenow", "-14");
  await expect(level.getByText("-14 dB")).toBeVisible();
  await expect.poll(() => bar(page)).toBeGreaterThan(0.7);

  await send(page, null);
  await expect(level).toHaveAttribute("aria-valuetext", "No reading");
  await expect.poll(() => bar(page)).toBe(0);

  await send(page, { peak: [0, 0] });
  await expect(level).toHaveAttribute("aria-valuetext", "Silent");
  await pause(page);
  await expect(level).toHaveAttribute("aria-valuetext", "Not playing");
});

test("f_239_no_frame_is_ever_announced_and_each_question_gets_one_answer", async ({
  page,
}) => {
  const said: string[] = [];
  await page.exposeFunction("__said", (text: string) => said.push(text));
  await page.evaluate(() => {
    for (const region of document.querySelectorAll(
      "[data-announcer] [aria-live]",
    )) {
      new MutationObserver(() => {
        const text = region.textContent.trim();
        if (text !== "") {
          (Reflect.get(window, "__said") as (text: string) => void)(text);
        }
      }).observe(region, {
        childList: true,
        characterData: true,
        subtree: true,
      });
    }
  });
  const about = () =>
    said.filter((text) => /sound|decibel|limit|playing|silent/i.test(text));

  await play(page, NOTE);
  await expect(meter(page)).toHaveAttribute("aria-valuetext", "-14 decibels");
  await send(page, HELD_DOWN);
  await expect(meter(page)).toHaveAttribute(
    "aria-valuetext",
    "-1 decibel, limiting",
  );
  await send(page, { peak: [0, 0] });
  await expect(meter(page)).toHaveAttribute(
    "aria-valuetext",
    "Silent, limited earlier",
  );
  expect(about()).toEqual([]);
  await expect(log(page).filter({ hasText: /decibel|limit/ })).toHaveCount(0);

  await send(page, NOTE);
  await expect(meter(page)).toHaveAttribute(
    "aria-valuetext",
    "-14 decibels, limited earlier",
  );
  await ask(page);
  const answer = /sending sound.*, peak -14 decibels\. The output was limited/;
  await expect(polite(page)).toHaveText(answer);
  await expect(log(page).filter({ hasText: answer })).toHaveCount(1);
  expect(about()).toHaveLength(1);
  // It plays on: the question is about the sound that plays (keyboard §9.2 item 4).
  await expect(
    page.getByRole("button", { name: "Pause", exact: true }),
  ).toBeVisible();

  await pause(page);
  await ask(page);
  await expect(polite(page)).toHaveText("Not playing.");
  await expect.poll(about).toHaveLength(2);
});

test("f_239_sonification_off_shows_at_once_not_with_the_next_anchor", async ({
  page,
}) => {
  await play(page, NOTE);
  await expect(meter(page)).toHaveAttribute("aria-valuetext", "-14 decibels");
  // S sends no clock anchor, so the meter must not wait for the next one.
  await command(page, "sonification", "Sonification on or off");
  await expect(meter(page)).toHaveAttribute(
    "aria-valuetext",
    "Sonification is off",
  );
  await expect.poll(() => bar(page)).toBe(0);
  await command(page, "sonification", "Sonification on or off");
  await expect(meter(page)).toHaveAttribute("aria-valuetext", "-14 decibels");
});

test("f_239_with_speech_off_only_why_nothing_is_heard_is_said", async ({
  page,
}) => {
  await play(page, NOTE);
  // One of speech, sonification and braille stays on.
  await command(page, "braille on", "Braille on or off");
  await command(page, "sonification", "Sonification on or off");
  await command(page, "speech on", "Speech on or off");
  await ask(page);
  await expect(polite(page)).toHaveText(
    /^Playing, but sonification is off\. "Sonification on or off" in the command palette/,
  );
  await command(page, "sonification", "Sonification on or off");
  await expect(meter(page)).toHaveAttribute("aria-valuetext", "-14 decibels");
  await ask(page);
  const level = /peak -14 decibels/;
  await expect(log(page).filter({ hasText: level })).toHaveCount(1);
  // Longer than the announcer takes to give it to the screen reader.
  await page.waitForTimeout(300);
  await expect(polite(page)).not.toHaveText(level);
});

test("hs_02_limiting_is_a_word_and_a_shape_that_lasts_until_new_sound", async ({
  page,
}) => {
  const level = meter(page);
  await play(page, HELD_DOWN);
  await expect(level.getByText("Limiting", { exact: true })).toBeVisible();
  await expect(level.locator("svg[data-severity=warning]")).toBeVisible();
  await pause(page);
  await expect(level).toHaveAttribute(
    "aria-valuetext",
    "Not playing, limited earlier",
  );
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(level.getByText("Limited earlier")).toBeVisible();
  await page.getByRole("button", { name: "Play", exact: true }).click();
  await expect(level.locator("svg")).toHaveCount(0);
});

test("dl_p09_the_bar_asks_for_no_animation_frame_at_rest_or_with_reduced_motion", async ({
  page,
}) => {
  const quiet = async () => {
    const before = await framesAsked(page);
    await page.waitForTimeout(500);
    return (await framesAsked(page)) - before;
  };
  // The start has its own; then nothing moves.
  await expect.poll(quiet).toBe(0);
  await play(page, NOTE);
  await expect(meter(page)).toHaveAttribute("aria-valuetext", "-14 decibels");
  expect(await quiet()).toBeGreaterThan(5);
  await pause(page);
  await expect.poll(quiet).toBe(0);

  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.getByRole("button", { name: "Play", exact: true }).click();
  await send(page, NOTE);
  await expect(meter(page)).toHaveAttribute("aria-valuetext", "-14 decibels");
  await expect.poll(() => bar(page)).toBeCloseTo(46 / 60, 1);
  expect(await quiet()).toBe(0);
});

const WIDTHS = [1440, 1280, 800, 640, 320];

for (const size of ["100%", "200%"]) {
  test(`a11y_25_no_text_of_the_meter_moves_the_layout_at_${size}`, async ({
    page,
  }) => {
    // The text size alone, as an operating system sets it.
    await page.addStyleTag({ content: `:root { font-size: ${size}; }` });
    const layout = () =>
      page.evaluate(() => {
        const level = document.querySelector('[role="meter"]');
        const region = level?.closest("footer");
        const line = level?.parentElement;
        const main = document.querySelector("main");
        if (!level || !region || !line || !main) throw new Error("no meter");
        const cut = [...level.children]
          .filter((part) => part.scrollWidth > part.clientWidth + 1)
          .map((part) => part.textContent);
        return {
          status: region.getBoundingClientRect().height,
          content: region.scrollHeight,
          line: line.getBoundingClientRect().height,
          parts: [...level.children].map((part) => {
            const { left, top } = part.getBoundingClientRect();
            return `${String(Math.round(left))},${String(Math.round(top - line.getBoundingClientRect().top))}`;
          }),
          cut,
          sideways: line.scrollWidth > line.clientWidth,
        };
      });
    const seen = new Map<number, string>();
    const check = async () => {
      for (const width of WIDTHS) {
        await page.setViewportSize({ width, height: 800 });
        const now = await layout();
        expect(now.cut, String(width)).toEqual([]);
        expect(now.sideways, String(width)).toBe(false);
        const text = JSON.stringify(now);
        expect(text, String(width)).toBe(seen.get(width) ?? text);
        seen.set(width, text);
      }
    };
    await page.setViewportSize({ width: 1280, height: 800 });
    // First without a mark: it must not take a place of its own when it comes.
    await play(page, NOTE);
    await expect(meter(page)).toHaveAttribute("aria-valuetext", /decibels$/);
    await check();
    await send(page, HELD_DOWN);
    await expect(meter(page)).toHaveAttribute("aria-valuetext", /limiting$/);
    await check();
    await send(page, NOTE);
    await expect(meter(page)).toHaveAttribute("aria-valuetext", /earlier$/);
    await check();
    await send(page, { peak: [1e-4, 1e-4] });
    await expect(meter(page)).toHaveAttribute("aria-valuetext", /^Below/);
    await check();
    await send(page, null);
    await expect(meter(page)).toHaveAttribute("aria-valuetext", /^No reading/);
    await check();
  });
}

test("a11y_25_the_meter_passes_axe_and_stays_readable_in_every_theme", async ({
  page,
}) => {
  // Without transitions: a colour half way between two themes is in neither.
  await page.emulateMedia({ reducedMotion: "reduce" });
  await play(page, HELD_DOWN);
  await expect(meter(page).getByText("Limiting")).toBeVisible();
  for (const theme of [
    "dark",
    "light",
    "highContrastDark",
    "highContrastLight",
  ]) {
    await page.evaluate((name) => {
      document.documentElement.dataset.theme = name;
    }, theme);
    expect(await seriousViolations(page), theme).toEqual([]);
  }
});

test("a11y_25_forced_colours_keep_the_bar_apart_from_its_track", async ({
  page,
  browserName,
}) => {
  test.skip(browserName === "webkit", "WebKit has no forced colours.");
  await page.emulateMedia({ forcedColors: "active" });
  await play(page, HELD_DOWN);
  await expect(meter(page).getByText("Limiting")).toBeVisible();
  const colours = await meter(page).evaluate((element) => {
    const fill = element.querySelector("[data-level-fill]");
    const track = fill?.parentElement;
    if (!fill || !track) throw new Error("no bar");
    const icon = element.querySelector("svg");
    return {
      fill: getComputedStyle(fill).backgroundColor,
      track: getComputedStyle(track).backgroundColor,
      outline: getComputedStyle(track).borderTopColor,
      icon: icon === null ? "" : getComputedStyle(icon).color,
    };
  });
  expect(colours.fill).not.toBe(colours.track);
  expect(colours.outline).toBe(colours.fill);
  expect(colours.icon).toBe(colours.fill);
});

test("a11y_05_the_line_that_stays_in_view_never_covers_the_focus", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.evaluate(() => {
    const host = Reflect.get(window, "__SONARITHM_MOCK__") as Host;
    for (let seq = 1; seq <= 60; seq += 1) {
      host.emit({
        event: "announcement",
        class: "navigation",
        interrupt: false,
        node: null,
        assertive: false,
        selfVoiced: false,
        muted: true,
        ticket: null,
        seq,
        speech: `Row ${String(seq)}`,
        display: `Row ${String(seq)}`,
      });
    }
  });
  await expect(log(page)).toHaveCount(60);
  const region = page.getByRole("contentinfo");
  const tab = region.getByRole("tab", { name: "Announcements" });
  await tab.focus();
  const covered = () =>
    tab.evaluate((element) => {
      const line = document.querySelector('[role="meter"]')?.parentElement;
      if (!line) throw new Error("no line");
      return (
        element.getBoundingClientRect().top <
        line.getBoundingClientRect().bottom
      );
    });
  // From each place the region can be scrolled to, back to the tab by keyboard.
  for (const top of [10, 25, 40, 60, 400]) {
    await page.keyboard.press("Tab");
    // Tab scrolls the region too, and on a slow machine only after this has set its place: set
    // it until it stays for two frames.
    await expect
      .poll(() =>
        region.evaluate(async (element, y) => {
          element.scrollTop = y;
          for (let frame = 0; frame < 2; frame += 1) {
            await new Promise(requestAnimationFrame);
          }
          return element.scrollTop;
        }, top),
      )
      .toBe(top);
    await page.keyboard.press("Shift+Tab");
    await expect(tab).toBeFocused();
    expect(await covered(), String(top)).toBe(false);
  }
});
