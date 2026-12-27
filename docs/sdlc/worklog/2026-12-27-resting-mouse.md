# 2026-12-27: A submenu that opened by itself over a resting mouse

> **Date(s):** 2026-12-27. **Phase:** B02. **Author:** Lane U session, written by an AI agent, not yet reviewed.
> **Related:** [F-295 and F-297](../../research-paper/findings-log.md), [the repairs before this](2026-12-27-webkit-repairs.md)

## Context and phase

B05 found it on the mock page: with the File menu opened by a key, and the mouse at rest where "Open recent" appears, the submenu opened within a second and took the focus from the keyboard.

## The finding (its number in the findings log is still to be given)

- **Cause:** the browser says that the mouse enters an item also when the menu opens, or scrolls, under a mouse that rests. For an ordinary menu item and for an option of a list, React Aria 3.54.0 moves the focus on such an "enter" only if the mouse is in use (`menu/useMenuItem`, `listbox/useOption`). For an item with a submenu it starts a timer of 200 ms without that check (`menu/useSubmenuTrigger`, `onHoverChange`). The submenu opens and takes the focus.
- **Where:** in Chromium the submenu had the focus about 220 ms after the browser's "enter", in WebKit about 260 ms, and WebKit says "enter" about 200 ms after the menu opens. "Open recent" is the only submenu in the app.
- **Also:** the same when a key scrolls the menu in a small window (320 × 256 px) and brings "Open recent" under the mouse.
- **Not affected:** ordinary items of the File, Speed and query menus and the options of a select, in both browsers.

## What was done

- The submenu's item hears of the mouse only once that has moved since the last key (`RealHoverItem`). It wraps the hover handler through React Aria's own `render` option; nothing of React Aria is changed or copied. A move of the mouse, also within the item, opens the submenu after the usual time. So does a click without a move.
- Whether the mouse has moved is read from its place in the window: the events that a browser makes by itself have the old place.
- A click made by a screen reader counts as a key. That is taken from how React Aria recognizes such clicks, and was not tried with one.

## Checks

- `apps/desktop/e2e/menu-mouse.spec.ts`: five tests. The two for the fault fail without the repair in Chromium and WebKit. The other three pass with and without it: the mouse and the keys as before, a click without a move, and the other menus and a select.
- These five ten times each: 50 of 50 in Chromium and in WebKit, one worker. The eight other files that use menus, lists or the frame (project, list keys, help, layers, small window, explorer, speed, palette): 93 pass in each. The whole browser suite and Firefox were not run.
- 373 unit tests, the 76 stories in four themes, types, lint and formatting pass.

## Next steps

- [ ] A number for the finding, and its entry in the findings log.
- [ ] The real app, a real mouse and a screen reader.
