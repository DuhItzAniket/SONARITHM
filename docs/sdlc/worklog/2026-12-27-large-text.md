# 2026-12-27: every control can be reached with large text in a small window

> **Date(s):** 2026-12-27. **Phase:** B02-T06 follow-up. **Author:** PLOTSONA session, written by an AI agent (Claude), coordinated by the coordinator session; no pushes.
> **Related:** [worklog conventions](README.md) · [F-248](../../research-paper/findings-log.md) · [design-language §4.3](../../design/design-language.md)

## Context and phase

- Phase: B02-T06, the application frame ([roadmap entry](../../planning/roadmap.md)).
- Starting point: at 640 × 480 px and 200 % text the region buttons lay under the workspace, and toolbars ran off the edge (F-248).

## What was done

- Toolbars, rows of tabs and groups of toggle buttons wrap. The top bar does not shrink. The middle part keeps 8rem, and the page scrolls down when the window is too low.
- Each scrolling region holds what is positioned inside it. Before, a switch in the Points tab scrolled the page away when it took the focus, at every size tried.
- The same for dialogs. Menus and lists higher than the window scroll. Q brings the "Ask" button into view first, because its menu opens there.
- `e2e/small-window.spec.ts`: every enabled control of the regions and of Preferences is focused forward and back, and must be in view, on top and ringed; then keys, wheel, menus and a dialog, with the page scrolled.
- `e2e/frame.spec.ts`: landmarks, F6, the Tab walk and axe at the two new sizes.
- The points table (after the join with the table search): "Points", "Next point of lowest confidence" and a delete bring the row's place into view first, since the table renders only the rows inside the window (F-295).
- React Aria 3.54.0: of the workarounds for F-295, the text row keys and the keyboard modality are still needed (six tests fail without either, Chromium). `preventDefault` and Cmd+Home/End now come from the library too; they stay until WebKit is tried without them.
- The points table keeps the focused row in view, with its ring, when its rows change (F-295): an undo that puts a point back above it, or takes it away, and a delete.
- After a change of the text or the window, a focused control that was in view stays in view (F-249, found by B05).

## Decisions

- **The frame stays as high as the window, and the page runs over.** A frame that grows would lose the heights its regions are measured from, such as the 40 % limit of the Status region.
- **8rem, not 10.** With 10rem the page scrolled by 10 to 17 px at 640 × 480 px and 100 % text.
- **The polarity buttons may use the panel's end padding,** as they did by accident. Without it the third one would wrap at the Inspector's first width.

## Problems and how they were solved

- A comparison of every element, before and after, found what the eye did not: the wrapping polarity buttons, and then a sentence below them that broke its lines elsewhere.
- An independent review of the first commit found what the tests had missed: the frame's new background covered the lower side of the focus ring in the top bar, the polarity buttons still wrapped beside a real scrollbar, and three tests could pass with their subject broken. All are repaired.
- React Aria scrolls to a focused menu item only in the menu itself. With the popover as the part that scrolls, fast keys now and then left the item out of view.
- Firefox, in CI, left the region that F6 went to mostly out of view: it scrolls less for a focus than the other two. The frame now scrolls by itself, and a test takes the browser's scrolling away.
- `points.spec.ts`, also Firefox in CI: a compile was held back after the correction it follows, but it starts by itself 600 ms after that, and a slow browser got there later. The test holds it first now. Play did wait, also for a compile that had started.
- The same file, Firefox in main's CI: a correction was looked for in the live region's present text, but the next message follows by itself 600 ms later, and a slow browser looked after that. The file now keeps a record of everything announced. The app loses neither message: when the two come together they are said as one text, and otherwise the first stands for at least 50 ms (new tests at four distances).
- Firefox makes every part that scrolls a Tab stop. Imitated in Chromium, the Tab walks still pass; the only such stops are the scrolling parts of Project and Inspector, which had the browser's own thin ring and now have the app's. In dialogs React Aria handles Tab itself, so there are none.
- Under a scrolling page, WebKit counts a mouse that lies still as used, and the focus rings go. The test uses the mouse last.

## Next steps

- [x] Page Down in the data table left the focused cell out of view at every window size tried, before this change too. Lane U repaired it (F-295), and the new test has Page Down since both branches are joined.
- [x] The height of table rows at large text: repaired by Lane U (F-296).
- [x] A column heading of two lines showed only the first: each column is at least as wide as its heading, up to 16rem.
- [ ] A heading of more than about 30 characters still loses its end.
- [ ] Space in the chart explorer: keyboard §5.3 gives it to Play, but nothing binds it yet, so it scrolls the workspace.
- [x] The Inspector at 200 % text from 960 px wide: the breakpoints and the side widths follow the text size (coordinator's decision; design-language §4.3). The focus stays in its region when the layout changes; before, it was lost.
- [x] B05: the real app on Windows (462ce430) at 640 × 480 and 1280 × 800 px, with the text enlarged in the page: no fault. That was before the breakpoints followed the text size.
- [ ] The new breakpoints in the real app, and the text size of Windows: not known whether WebView2 follows it.
- [ ] The chart image of the Points tab is 2 px wider than its place, so the workspace can scroll sideways by that much. Older than this change.
