// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, userEvent, waitFor, within } from "storybook/test";

import { storyLocalizer } from "../../.storybook/localizer.ts";
import {
  MenuButton,
  MenuItem,
  MenuSection,
  MenuSeparator,
  Submenu,
} from "./Menu.tsx";

const t = storyLocalizer();

/** File names are data, not UI text. */
const RECENT = ["temps.csv", "rainfall.parquet"];

function FileMenu() {
  return (
    <MenuButton label={t.format("ui-menu-file")}>
      <MenuItem id="open" shortcut="Ctrl+O">
        {t.format("ui-open-file")}
      </MenuItem>
      <Submenu label={t.format("ui-recent-files")}>
        {RECENT.map((name) => (
          <MenuItem key={name} id={name}>
            {name}
          </MenuItem>
        ))}
      </Submenu>
      <MenuSeparator />
      <MenuItem id="export" shortcut="Ctrl+E">
        {t.format("ui-export-audio")}
      </MenuItem>
      <MenuItem id="close" shortcut="Ctrl+W">
        {t.format("ui-close-window")}
      </MenuItem>
    </MenuButton>
  );
}

const meta = {
  title: "Components/Menu",
  component: FileMenu,
} satisfies Meta<typeof FileMenu>;

export default meta;

/**
 * Enter opens the menu on its first item, arrows move, ArrowRight opens the submenu, and
 * Escape closes everything and returns focus to the button.
 */
export const File: StoryObj<typeof meta> = {
  play: async ({ canvasElement }) => {
    const trigger = within(canvasElement).getByRole("button", {
      name: t.format("ui-menu-file"),
    });
    await userEvent.tab();
    await userEvent.keyboard("{Enter}");
    const page = within(document.body);
    const menu = await page.findByRole("menu", {
      name: t.format("ui-menu-file"),
    });
    await expect(menu).toBeInTheDocument();
    await expect(
      page.getByRole("menuitem", { name: /Open file/ }),
    ).toHaveFocus();
    await userEvent.keyboard("{ArrowDown}");
    await expect(
      page.getByRole("menuitem", { name: t.format("ui-recent-files") }),
    ).toHaveFocus();
    await userEvent.keyboard("{ArrowRight}");
    await expect(
      await page.findByRole("menuitem", { name: "temps.csv" }),
    ).toHaveFocus();
    await userEvent.keyboard("{ArrowLeft}");
    await userEvent.keyboard("{Escape}");
    // Focus returns once the popover has closed, a frame after Escape.
    await waitFor(() => expect(page.queryByRole("menu")).toBeNull());
    await waitFor(() => expect(trigger).toHaveFocus());
  },
};

/** The chart explorer's query menu (keyboard §7): an item, then two named groups. */
function QueryMenu() {
  return (
    <MenuButton label={t.format("ui-explorer-query")}>
      <MenuItem id="summary">{t.format("ui-query-summary")}</MenuItem>
      <MenuSection title={t.format("ui-query-section-values")}>
        <MenuItem id="minimum">{t.format("ui-query-minimum")}</MenuItem>
        <MenuItem id="maximum">{t.format("ui-query-maximum")}</MenuItem>
        <MenuItem id="range">{t.format("ui-query-range")}</MenuItem>
        <MenuItem id="valueAt">{t.format("ui-query-value-at")}</MenuItem>
      </MenuSection>
      <MenuSection title={t.format("ui-query-section-statistics")}>
        <MenuItem id="mean">{t.format("ui-query-mean")}</MenuItem>
        <MenuItem id="median">{t.format("ui-query-median")}</MenuItem>
        <MenuItem id="mode">{t.format("ui-query-mode")}</MenuItem>
        <MenuItem id="standardDeviation">
          {t.format("ui-query-standard-deviation")}
        </MenuItem>
        <MenuItem id="sum">{t.format("ui-query-sum")}</MenuItem>
        <MenuItem id="count">{t.format("ui-query-count")}</MenuItem>
      </MenuSection>
    </MenuButton>
  );
}

/**
 * Sections are groups named by their visible heading; the arrows cross from one group
 * into the next, and type-ahead matches several letters ("med" reaches Median past
 * Minimum, Maximum and Mean).
 */
export const Sections: StoryObj<typeof meta> = {
  render: () => <QueryMenu />,
  play: async () => {
    await userEvent.tab();
    await userEvent.keyboard("{Enter}");
    const page = within(document.body);
    await page.findByRole("menu", { name: t.format("ui-explorer-query") });
    await expect(
      page.getByRole("group", { name: t.format("ui-query-section-values") }),
    ).toBeInTheDocument();
    const statistics = page.getByRole("group", {
      name: t.format("ui-query-section-statistics"),
    });
    await expect(
      within(statistics)
        .getAllByRole("menuitem")
        .map((item) => item.textContent),
    ).toEqual([
      t.format("ui-query-mean"),
      t.format("ui-query-median"),
      t.format("ui-query-mode"),
      t.format("ui-query-standard-deviation"),
      t.format("ui-query-sum"),
      t.format("ui-query-count"),
    ]);
    // From Value at x…, the last of Values, ArrowDown enters Statistics.
    await userEvent.keyboard("{ArrowDown}{ArrowDown}{ArrowDown}{ArrowDown}");
    await expect(
      page.getByRole("menuitem", { name: t.format("ui-query-value-at") }),
    ).toHaveFocus();
    await userEvent.keyboard("{ArrowDown}");
    await expect(
      page.getByRole("menuitem", { name: t.format("ui-query-mean") }),
    ).toHaveFocus();
    await userEvent.keyboard("med");
    await expect(
      page.getByRole("menuitem", { name: t.format("ui-query-median") }),
    ).toHaveFocus();
    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(page.queryByRole("menu")).toBeNull());
  },
};

/** A menu that sets one value: the chosen item has a check mark and says it is checked. */
export const Choice: StoryObj<typeof meta> = {
  render: () => (
    <MenuButton
      label={t.format("ui-speed", { speed: { number: 1.5 } })}
      selectionMode="single"
      disallowEmptySelection
      defaultSelectedKeys={["1.5"]}
    >
      <MenuSection title={t.format("ui-speed-pitch")}>
        {[1, 1.5, 2].map((speed) => (
          <MenuItem key={speed} id={String(speed)}>
            {t.format("ui-speed-option", { speed: { number: speed } })}
          </MenuItem>
        ))}
      </MenuSection>
    </MenuButton>
  ),
  play: async () => {
    await userEvent.tab();
    await userEvent.keyboard("{Enter}");
    const page = within(document.body);
    const chosen = await page.findByRole("menuitemradio", {
      name: t.format("ui-speed-option", { speed: { number: 1.5 } }),
    });
    await expect(chosen).toHaveAttribute("aria-checked", "true");
    // The menu opens on the value that is set.
    await waitFor(() => expect(chosen).toHaveFocus());
  },
};

const onUnavailable = fn();

/** A menu that cannot be opened now stays reachable, and says why. */
export const Unavailable: StoryObj<typeof meta> = {
  render: () => (
    <>
      <MenuButton
        label={t.format("ui-speed", { speed: { number: 1 } })}
        unavailable={{ describedBy: "why", onPress: onUnavailable }}
      >
        <MenuItem id="1">
          {t.format("ui-speed-option", { speed: { number: 1 } })}
        </MenuItem>
      </MenuButton>
      <p id="why">{t.format("ui-speed-live")}</p>
    </>
  ),
  play: async ({ canvasElement }) => {
    onUnavailable.mockClear();
    const button = within(canvasElement).getByRole("button");
    await userEvent.tab();
    await expect(button).toHaveFocus();
    await expect(button).toHaveAttribute("aria-disabled", "true");
    await expect(button).toHaveAccessibleDescription(t.format("ui-speed-live"));
    await userEvent.keyboard("{Enter}");
    await expect(onUnavailable).toHaveBeenCalledOnce();
    await expect(within(document.body).queryByRole("menu")).toBeNull();
    await expect(button).toHaveFocus();
  },
};
