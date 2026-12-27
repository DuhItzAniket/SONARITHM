// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import AxeBuilder from "@axe-core/playwright";
import type { Page } from "@playwright/test";

/** The WCAG 2.2 A and AA rules (A11Y-31). */
const TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];

/**
 * Hides `ariaLabelledByElements` from the page's scripts, axe among them, and returns what
 * puts it back. axe then finds the labels by the `aria-labelledby` attribute instead, with
 * the same result (F-226). Only a label that a script sets by that property, without the
 * attribute, would be reported as missing; the app sets none.
 */
async function hideLabelProperty(page: Page): Promise<() => Promise<void>> {
  const native = await page.evaluateHandle(() => {
    const name = "ariaLabelledByElements";
    const found = Object.getOwnPropertyDescriptor(Element.prototype, name);
    if (found === undefined) throw new Error(`Element has no ${name}.`);
    Object.defineProperty(Element.prototype, name, {
      configurable: true,
      writable: true,
      value: undefined,
    });
    return found;
  });
  return () =>
    native.evaluate((found) => {
      Object.defineProperty(Element.prototype, "ariaLabelledByElements", found);
    });
}

/**
 * axe's serious and critical violations on the page (testing-strategy §13.1), as
 * `rule: target` lines; empty when the page passes.
 *
 * Playwright 1.65's Firefox crashes the page when a control that a test looked up by its
 * name has its `ariaLabelledByElements` read by the page too, as axe does (F-226). So in
 * Firefox axe does not read it; Chromium and WebKit run the scan as it is. Remove this when
 * the tests run on Playwright 1.66 or later (#487).
 */
export async function seriousViolations(page: Page): Promise<string[]> {
  const firefox = page.context().browser()?.browserType().name() === "firefox";
  const putBack = firefox ? await hideLabelProperty(page) : null;
  const results = await new AxeBuilder({ page }).withTags(TAGS).analyze();
  await putBack?.();
  return results.violations
    .filter((v) => v.impact === "serious" || v.impact === "critical")
    .flatMap((v) => v.nodes.map((node) => `${v.id}: ${node.target.join(" ")}`));
}
