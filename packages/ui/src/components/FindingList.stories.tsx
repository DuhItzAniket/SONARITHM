// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { expect, userEvent, waitFor, within } from "storybook/test";

import { storyLocalizer } from "../../.storybook/localizer.ts";
import type { FindingFix, FindingRow } from "./FindingList.tsx";
import { FindingList } from "./FindingList.tsx";

const t = storyLocalizer();

const LOOKING: FindingFix = {
  kind: "text",
  text: t.format("ui-checks-fix-state", { state: "looking" }),
};
const FIX_NAME = t.format("ui-checks-fix", {
  what: t.format("fix-pan", { track: "rain" }),
});
const FOUND: FindingFix = { kind: "action", label: FIX_NAME };

function rows(fix: FindingFix): readonly FindingRow[] {
  return [
    {
      id: "pan",
      severity: "warning",
      severityLabel: t.format("ui-severity-warning"),
      message: "Track `rain`: field `rain` drives both pitch and pan (SDR-27).",
      details: [],
      actions: [
        {
          id: "about",
          label: t.format("ui-checks-about-rule", { rules: "SDR-27" }),
        },
      ],
      fix,
    },
    {
      id: "pace",
      severity: "warning",
      severityLabel: t.format("ui-severity-warning"),
      message: "Track `rain`: the tones come at 12.0 per second (SDR-19).",
      details: [
        t.format("finding-pace-from", { kind: "profile", name: "Quick" }),
      ],
      actions: [],
      fix: null,
    },
  ];
}

function Findings({ found }: { readonly found: boolean }) {
  const [fix, setFix] = useState(found ? FOUND : LOOKING);
  const [did, setDid] = useState("");
  return (
    <>
      <h3 id="findings">{t.format("ui-checks-findings")}</h3>
      <FindingList
        labelledBy="findings"
        rows={rows(fix)}
        empty={t.format("ui-checks-none", { state: "ready" })}
        onActivate={(row) => {
          setDid(`go to ${row}`);
        }}
        onAction={(row, action) => {
          setDid(`${action} ${row}`);
        }}
      />
      <output data-testid="did">{did}</output>
      <button
        type="button"
        data-testid="found"
        hidden
        onClick={() => {
          setFix(FOUND);
        }}
      >
        {FIX_NAME}
      </button>
    </>
  );
}

const meta = {
  title: "Components/FindingList",
  component: Findings,
  args: { found: true },
} satisfies Meta<typeof Findings>;

export default meta;

/**
 * One Tab stop: the arrows move through the rows, Enter goes to the source, Right Arrow goes
 * to a row's buttons and Left Arrow back (keyboard §5.10).
 */
export const Rows: StoryObj<typeof meta> = {
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const did = canvas.getByTestId("did");
    const list = canvas.getByRole("grid", {
      name: t.format("ui-checks-findings"),
    });
    const [pan, pace] = within(list).getAllByRole("row");
    await userEvent.tab();
    await expect(pan).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    await expect(did).toHaveTextContent("go to pan");
    await userEvent.keyboard("{ArrowRight}{Enter}");
    await expect(did).toHaveTextContent("about pan");
    await userEvent.keyboard("{ArrowRight}{Enter}");
    await expect(did).toHaveTextContent("fix pan");
    await userEvent.keyboard("{ArrowDown}");
    await expect(pace).toHaveFocus();
    await expect(pace).toHaveTextContent("Quick");
  },
};

/**
 * A fix that is found while the focus is on its row: the row keeps its place, its focus and
 * its name, and takes the new name once the focus has left.
 */
export const FixComesLater: StoryObj<typeof meta> = {
  args: { found: false },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const [pan] = canvas.getAllByRole("row");
    if (pan === undefined) throw new Error("no row");
    await userEvent.tab();
    const name = pan.getAttribute("aria-label");
    const { height } = pan.getBoundingClientRect();
    canvas.getByTestId("found").click();
    await expect(
      await canvas.findByRole("button", {
        name: FIX_NAME,
      }),
    ).toBeVisible();
    await expect(pan).toHaveFocus();
    await expect(pan.getAttribute("aria-label")).toBe(name);
    await expect(pan.getBoundingClientRect().height).toBe(height);
    await userEvent.keyboard("{ArrowDown}");
    await waitFor(() => expect(pan.getAttribute("aria-label")).not.toBe(name));
  },
};
