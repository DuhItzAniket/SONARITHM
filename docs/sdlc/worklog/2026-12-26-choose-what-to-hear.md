# 2026-12-26: Choose what to hear (B05, C03)

> **Date(s):** 2026-12-26. **Phase:** B05. **Author:** Lane U session, written by an AI agent, not yet reviewed.
> **Related:** [F-291](../../research-paper/findings-log.md), [keyboard §5.15](../../design/keyboard-and-navigation.md), [09 §3](../../architecture/09-desktop-app.md)

## Context and phase

- While planning live sound, this lane found that no UI code sent `spec_quick`: an opened CSV or function could not be heard without a spec written by hand. The mock host hid it.
- Branch `quick-spec-dialog`, from `next-frontend` (185fddd5). Frontend only; no Rust code changed and no cargo was run.

## What was done

- "Choose what to hear…" (`data.quickSpec`): a dialog with the value and the x field, then `spec_quick` and `compile`.
- Opening a data file or a function says the next step, or why nothing in it can be heard.
- Play and the chart explorer say why they do nothing yet.
- The mock host refuses what the app core refuses.
- Texts, release notes and the changelog that promised a command nobody could run are corrected.

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| 20 E2E tests failed with the stricter mock host | they played, explored or exported without a compiled spec | T-18 goes through the dialog; the others declare a session that starts with a chosen sound (`__SONARITHM_MOCK_COMPILED__`) |
| A disabled Play cannot be reached, so its reason cannot be read | `disabled` takes a button out of the Tab order | `aria-disabled` with a description; pressing it says the reason |
| The focus was lost when the button that opened the dialog went away | "No spec yet" goes when a spec is made | the focus moves to Play |

## Findings to log

- F-291, logged.

## Next steps

- [ ] The built app, driven once with a real CSV, by keyboard. The two Rust catalogue tests in `sonarithm-i18n` have a new sample argument and were not run.
- [ ] Decide: a first sound for a table with one number field (`spec_quick` refuses it; an app-core change).
- [ ] Decide: whether Undo, Redo, the Inspector and the calculator compile what they change.
