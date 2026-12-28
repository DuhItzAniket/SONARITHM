// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import {
  Button,
  Splitter,
  ToggleButton,
  ToggleButtonGroup,
} from "@sonarithm/ui";
import type { FocusEvent, ReactNode, RefObject } from "react";
import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";

import { useCommand } from "../../commands/context.tsx";
import { useLocalizer } from "../../i18n.ts";
import { watchFocus } from "./focus-in-view.ts";
import styles from "./frame.module.css";
import type { Layout, RegionId, SwitchableRegion } from "./regions.ts";
import {
  isSwitchable,
  layoutFor,
  nextRegion,
  REGIONS,
  ROOT_PX,
  SIDE_WIDTH,
  SWITCHABLE,
} from "./regions.ts";

/** What the frame shows in each region. */
export interface FrameProps {
  readonly top: ReactNode;
  readonly project: ReactNode;
  readonly workspace: ReactNode;
  readonly inspector: ReactNode;
  readonly status: ReactNode;
  /**
   * Where the keyboard focus goes once the app is ready (09 §7): the project region, whose
   * first control is the project tree once it holds one. `null` while starting. It moves
   * only if nothing has the focus yet.
   */
  readonly startIn?: RegionId | null;
}

type Side = "project" | "inspector";

/**
 * Controls that take focus with Tab, for landing in a region the first time. The splitter
 * at a region's edge belongs to the frame, not to the region, so it is never the first
 * (F-236).
 */
const TABBABLE =
  'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"], [role="separator"])';

/**
 * What names a region that has nothing to use yet, such as the project's name. With the focus
 * on the region itself, NVDA reads all that is in it, before the result of what was done and
 * each time a dialog gives the focus back (F-308).
 */
const ELSE = "[data-lands-else]";

/**
 * Focuses `remembered` if it is still inside `element` and shown, otherwise the first shown
 * Tab stop of the region's `data-lands-first` part (the transport in the top bar, keyboard
 * §3), otherwise the region's first shown Tab stop, otherwise its {@link ELSE} part, otherwise the
 * region itself. What has the focus is brought into view: all of it, or its start where it is higher than the window.
 */
function focusIn(
  element: HTMLElement | undefined,
  remembered: HTMLElement | undefined,
): void {
  if (element === undefined) {
    return;
  }
  const firstOf = (part: Element | null) =>
    part === null
      ? undefined
      : [...part.querySelectorAll<HTMLElement>(TABBABLE)].find(
          (el) => el.getClientRects().length > 0,
        );
  const first =
    firstOf(element.querySelector("[data-lands-first]")) ?? firstOf(element);
  const target =
    remembered?.isConnected === true &&
    element.contains(remembered) &&
    remembered.getClientRects().length > 0
      ? remembered
      : (first ?? element.querySelector<HTMLElement>(ELSE) ?? element);
  target.focus();
  // Browsers differ in how far they scroll for a focus. Firefox leaves a region where it is
  // when part of it is in view, so in a low window F6 went to one that was mostly out of it.
  target.scrollIntoView({ block: "nearest", inline: "nearest" });
}

/** How the window and the text size lay out the frame. */
interface Room {
  readonly layout: Layout;
  /** The text size: 1 is 100 %, 2 is 200 %. */
  readonly textScale: number;
}

function roomNow(): Room {
  const rootPx = Number.parseFloat(
    getComputedStyle(document.documentElement).fontSize,
  );
  const textScale = rootPx > 0 ? rootPx / ROOT_PX : 1;
  return { layout: layoutFor(window.innerWidth, textScale), textScale };
}

/**
 * The current layout and text size (design-language §4.3), and the `ref` of an element whose
 * height is the root font size: nothing else says that the text size changed.
 */
function useRoom(
  onLayout: (layout: Layout) => void,
): readonly [Room, RefObject<HTMLDivElement | null>] {
  const [room, setRoom] = useState(roomNow);
  const sized = useRef<HTMLDivElement>(null);
  const known = useRef(room);
  const changed = useRef(onLayout);
  useLayoutEffect(() => {
    changed.current = onLayout;
  });
  useEffect(() => {
    const focus = watchFocus();
    const update = () => {
      focus.changed();
      const next = roomNow();
      const { layout, textScale } = known.current;
      if (next.layout === layout && next.textScale === textScale) return;
      known.current = next;
      if (next.layout !== layout) changed.current(next.layout);
      setRoom(next);
    };
    window.addEventListener("resize", update);
    const observer = new ResizeObserver(update);
    if (sized.current !== null) observer.observe(sized.current);
    return () => {
      window.removeEventListener("resize", update);
      observer.disconnect();
      focus.stop();
    };
  }, []);
  return [room, sized];
}

/** The region that holds the focus. */
function focusedRegion(): RegionId | null {
  return (
    (document.activeElement?.closest<HTMLElement>("[data-region]")?.dataset
      .region as RegionId | undefined) ?? null
  );
}

/**
 * The application frame (B02-T06; design-language §4, keyboard-and-navigation §3): five
 * fixed regions, each a landmark, in a constant F6 order. F6 and Shift+F6 move between them,
 * landing on the region's last focused element, or its first control the first time.
 * The region commands are registered with the command registry (B02-T07).
 * Splitters resize the side regions by keyboard or pointer, and Enter collapses one into a
 * single "Expand" control that stays in the F6 cycle. Medium windows collapse both sides
 * to rails that open over the workspace edge; Narrow windows show one of Project, Workspace
 * and Inspector at a time, and F6 into a hidden one shows it.
 */
export function Frame(props: FrameProps) {
  const t = useLocalizer();
  const workspaceTitle = useId();
  const ids = { project: useId(), inspector: useId() };
  // Registries filled by ref callbacks and focus events; stable for the frame's lifetime.
  const [regions] = useState(() => new Map<RegionId, HTMLElement>());
  const [lastFocused] = useState(() => new Map<RegionId, HTMLElement>());
  const [widths, setWidths] = useState<Record<Side, number>>({
    project: SIDE_WIDTH.project.initial,
    inspector: SIDE_WIDTH.inspector.initial,
  });
  // Collapsed sides per layout: Medium windows start with both sides as rails.
  const [collapsedBy, setCollapsedBy] = useState<
    Record<Layout, Record<Side, boolean>>
  >({
    wide: { project: false, inspector: false },
    medium: { project: true, inspector: true },
    narrow: { project: false, inspector: false },
  });
  const [shown, setShown] = useState<SwitchableRegion>("workspace");
  // Where the focus belongs once a new layout is drawn.
  const focusedBefore = useRef<RegionId | null>(null);
  // What the start gave the focus to (below): nobody has chosen that region.
  const startFocus = useRef<Element | null>(null);
  const [{ layout, textScale }, sized] = useRoom((next) => {
    const byStart =
      startFocus.current !== null &&
      document.activeElement === startFocus.current;
    // Narrow starts in the region it shows (design-language §4.3), so it goes there too.
    const region = next === "narrow" && byStart ? shown : focusedRegion();
    focusedBefore.current = region;
    // Narrow shows one of the three: the one with the focus, not another.
    if (next === "narrow" && region !== null && isSwitchable(region)) {
      setShown(region);
    }
  });
  const collapsed = collapsedBy[layout];
  const setCollapsed = (side: Side, value: boolean) => {
    setCollapsedBy((all) => ({
      ...all,
      [layout]: { ...all[layout], [side]: value },
    }));
  };
  const [focusRequest, setFocusRequest] = useState<{
    region: RegionId;
    seq: number;
  } | null>(null);

  const goTo = (region: RegionId) => {
    if (layout === "narrow" && isSwitchable(region)) {
      setShown(region);
    }
    setFocusRequest((previous) => ({
      region,
      seq: (previous?.seq ?? 0) + 1,
    }));
  };

  // The region commands (KB-05, keyboard §5.2), dispatched by the command registry.
  useCommand("view.nextRegion", () => {
    goTo(nextRegion(focusedRegion(), false));
  });
  useCommand("view.prevRegion", () => {
    goTo(nextRegion(focusedRegion(), true));
  });
  useCommand("view.announcements", () => {
    goTo("status");
  });
  useCommand("view.toggleRegion", () => {
    const region = focusedRegion();
    if (region === "project" || region === "inspector") {
      setCollapsed(region, !collapsed[region]);
      goTo(region);
    }
  });

  // Focus moves after the render that shows the target region.
  useEffect(() => {
    if (focusRequest !== null) {
      focusIn(
        regions.get(focusRequest.region),
        lastFocused.get(focusRequest.region),
      );
    }
  }, [focusRequest, regions, lastFocused]);

  // A new layout can take the focused control away, as when a side region becomes a rail: the
  // focus stays in its region then, there on "Expand". As the layout is drawn, not after: the
  // next change can come first, and this would forget what that one noted.
  useLayoutEffect(() => {
    const region = focusedBefore.current;
    focusedBefore.current = null;
    const active = document.activeElement;
    const lost =
      active === null ||
      active === document.body ||
      active.getClientRects().length === 0;
    if (region !== null && lost) {
      focusIn(regions.get(region), lastFocused.get(region));
    }
  }, [layout, regions, lastFocused]);

  // Start-up (09 §7, B01-T07): once ready, the focus lands in the project region, without
  // a splash or a dialog in the way. In Narrow, where the workspace is shown first
  // (design-language §4.3), it lands there instead. A focus the user already moved stays.
  const started = useRef(false);
  const startIn = props.startIn ?? null;
  useEffect(() => {
    if (startIn === null || started.current) {
      return;
    }
    started.current = true;
    const active = document.activeElement;
    if (active !== null && active !== document.body) {
      return;
    }
    const region =
      layout === "narrow" && isSwitchable(startIn) ? shown : startIn;
    focusIn(regions.get(region), undefined);
    startFocus.current = document.activeElement;
  }, [startIn, layout, shown, regions]);

  const region = (id: RegionId) => ({
    ref: (element: HTMLElement | null) => {
      if (element === null) {
        regions.delete(id);
      } else {
        regions.set(id, element);
      }
    },
    "data-region": id,
    tabIndex: -1,
    onFocus: (event: FocusEvent<HTMLElement>) => {
      // From here on the person moves the focus, also back to where the start put it.
      if (event.target !== startFocus.current) startFocus.current = null;
      // The part that names the region stands for it: once there is a control, F6 goes there.
      if (event.target !== event.currentTarget && !event.target.matches(ELSE)) {
        lastFocused.set(id, event.target);
      }
    },
    hidden: layout === "narrow" && isSwitchable(id) && id !== shown,
  });

  const sideNames: Record<Side, string> = {
    project: t.format("ui-project"),
    inspector: t.format("ui-region-inspector"),
  };

  const side = (id: Side, content: ReactNode) => {
    const name = sideNames[id];
    const isCollapsed = layout !== "narrow" && collapsed[id];
    const limits = SIDE_WIDTH[id];
    // The widths are kept for text at 100 %, and shown and set as they are now.
    const px = (value: number) => Math.round(value * textScale);
    const splitter = layout === "wide" && !isCollapsed && (
      <Splitter
        helpTopic="splitter"
        label={t.format("ui-resize-region", { name })}
        controls={ids[id]}
        value={px(widths[id])}
        min={px(limits.min)}
        max={px(limits.max)}
        valueText={t.format("ui-width-pixels", {
          value: { number: px(widths[id]) },
        })}
        edge={id === "project" ? "end" : "start"}
        onChange={(value) => {
          setWidths((w) => ({ ...w, [id]: value / textScale }));
        }}
        onCollapse={() => {
          setCollapsed(id, true);
          goTo(id);
        }}
      />
    );
    const body = isCollapsed ? (
      <Button
        variant="quiet"
        onPress={() => {
          setCollapsed(id, false);
          goTo(id);
        }}
      >
        {t.format("ui-expand-region", { name })}
      </Button>
    ) : (
      <div className={styles.sideContent}>
        <h2 className={styles.heading}>{name}</h2>
        {content}
      </div>
    );
    return { name, isCollapsed, splitter, body };
  };

  const project = side("project", props.project);
  const inspector = side("inspector", props.inspector);
  const width = (id: Side, isCollapsed: boolean) =>
    layout === "narrow" || isCollapsed
      ? undefined
      : { inlineSize: `${String(widths[id] / ROOT_PX)}rem` };

  return (
    <div className={styles.frame} data-layout={layout}>
      <div ref={sized} className={styles.textSize} aria-hidden="true" />
      <header {...region("top")} className={styles.top}>
        {props.top}
        {layout === "narrow" && (
          <ToggleButtonGroup
            label={t.format("ui-region-switcher")}
            selectionMode="single"
            disallowEmptySelection
            selectedKeys={[shown]}
            onSelectionChange={(keys) => {
              const [key] = [...keys];
              if (typeof key === "string" && isSwitchable(key as RegionId)) {
                setShown(key as SwitchableRegion);
              }
            }}
          >
            {SWITCHABLE.map((id) => (
              <ToggleButton key={id} id={id}>
                {id === "workspace"
                  ? t.format("ui-region-workspace")
                  : sideNames[id]}
              </ToggleButton>
            ))}
          </ToggleButtonGroup>
        )}
      </header>
      <div className={styles.body}>
        <nav
          {...region("project")}
          id={ids.project}
          aria-label={project.name}
          className={styles.side}
          data-side="project"
          data-collapsed={project.isCollapsed || undefined}
          style={width("project", project.isCollapsed)}
        >
          {project.body}
          {project.splitter}
        </nav>
        <main
          {...region("workspace")}
          aria-labelledby={workspaceTitle}
          className={styles.workspace}
        >
          <h1 id={workspaceTitle} className={styles.visuallyHidden}>
            {t.format("ui-region-workspace")}
          </h1>
          {props.workspace}
        </main>
        <aside
          {...region("inspector")}
          id={ids.inspector}
          aria-label={inspector.name}
          className={styles.side}
          data-side="inspector"
          data-collapsed={inspector.isCollapsed || undefined}
          style={width("inspector", inspector.isCollapsed)}
        >
          {inspector.splitter}
          {inspector.body}
        </aside>
      </div>
      <footer
        {...region("status")}
        aria-label={t.format("ui-region-status")}
        className={styles.status}
      >
        {props.status}
      </footer>
    </div>
  );
}

/** The regions, for tests and the command registry (B02-T07). */
export { REGIONS };
