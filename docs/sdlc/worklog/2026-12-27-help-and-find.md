# 2026-12-27: Help on F1, Find on Ctrl+F, and announcements behind a dialog

> **Date(s):** 2026-12-27. **Phase:** B07-T01 (context help, built early), B02, B03. **Author:** Lane U session, written by an AI agent, not yet reviewed.
> **Related:** [keyboard §5.17 and §5.18](../../design/keyboard-and-navigation.md), [F-294](../../research-paper/findings-log.md)

## Context and phase

The keyboard map promised F1 and Primary+F everywhere. F1 worked only in the chart explorer, Primary+F only there and in the spec editor. The coordinator approved the design before it was built.

## What was done

- **F1:** one dialog that says what the focused place is and which keys it has, from `data-help` on the places and one table of topics (`src/help/topics.ts`). It opens over a dialog too.
- **Primary+F:** one command that passes the key on to "Find a value" or the editor's search, and otherwise says in words why it cannot search.
- **"Find a value":** refuses at once when there is nothing to find, names the data it searches when another file is shown, refuses an empty field in words, and no longer hands its value to "Go to an x value".
- **Announcements behind a dialog** (F-294), found while the design was checked. It is a commit of its own.

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| The announcer was not heard while anything was open | React Aria makes the rest of the page inert, the live regions included | they carry React Aria's mark for live announcers |
| Two messages would then have come twice | they had been written while one of the two routes was silent | one route each (F-294) |
| The first help listed Shift+Up under the transport, where it does nothing | the key belongs to the explorer's scope | a key is shown only where it works |
| F1 could not tell a dialog from a menu | React Aria gives the popovers of menus and lists the dialog role | the app's own dialogs carry a mark |

## Decisions

- No filter for the Project region until it has its tree; until then Primary+F says so there (coordinator).
- No `aria-describedby` on the help, because of F-237 (INFER).

## Checks

- Browser tests in Chromium and WebKit: help, find, explorer, quick, dialogs, palette, keymap and frame; in Chromium also table and braille. All passed. The full browser run and Firefox have not been run.
- 255 unit tests, types, lint and formatting pass; axe finds nothing in the help and in "Find a value".
- Three read-only reviews of the changes; what they confirmed is fixed.
- Real app (B05, 611fdaa6, Windows): F1 opens the right help in the table, the explorer, the Spec editor, Status and over dialogs, and Escape gives the focus back; Find opens in the Plot and Spec tabs and is refused in words in the Table tab. Ctrl+F was tested as an event in the page only.
- No screen reader was tried. B05's lane found beforehand that WebView2 takes none of F1, Ctrl+F, F3 and Ctrl+G.

## Next steps

- [x] Searching the table: `table_find` in the app core, approved for ADR-0017 with limits; then F3 and Shift+F3 ([worklog](2026-12-27-table-find.md)).
- [ ] Hear F1, Primary+F and F-294's list with NVDA, then the other screen readers.
- [ ] B07-T01: the tutorial.
