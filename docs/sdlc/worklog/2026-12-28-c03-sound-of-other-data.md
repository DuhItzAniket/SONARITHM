# 2026-12-28: What stays when another file is heard (F-326, F-327, F-328)

> **Date(s):** 2026-12-28. **Phase:** C03, B03, B05. **Author:** CURVASONA session, written by an AI agent, not yet reviewed.
> **Related:** [ADR-0017](../../decisions/0017-ipc-protocol-v1.md) (transport, filters), [keyboard and navigation §5.8](../../design/keyboard-and-navigation.md)

## Context and phase

- B05's walk in the real app found a typed speed-up and a playhead that stayed when another file was opened. Local branch `first-play-of-new-data`, from `batch/next` (6435a720). For v0.4.0. No protocol change.

## What was done

- The calculator has one k for each dataset, and the field says when the listener set it.
- The app core knows which data its Score is of. The sound of other data starts at 0, without the loop and the filters of the last one.
- A loop over the whole sound covers the whole sound after an edit too.

## Decisions

| Decision | Why | Record |
|---|---|---|
| "Other data" is another source in the spec, not another spec | an edit must keep the place; the dataset's ID is never used twice in a project | ADR-0017 |
| Records written in the spec are other data as soon as one changes | hearing the beginning again costs less than missing it without a word | `same_data` |
| The speed stays | it is the listener's setting, not the sound's | ADR-0017 |
| The description of k changes only outside the field | some screen readers read it again when it changes (F-294) | keyboard §5.8 |

## Findings to log

- F-326, F-327 and F-328.

## Next steps

- [ ] Decide what "the same place" is after a change of the speed-up or the pace (F-327, open).
- [ ] The focus after "Make an audification" lands on the main region, not on Play, when another button of the transport toolbar was used before: the toolbar passes the focus on to that button. Seen here, older than this change.
- [ ] The focus falls to the page when another file is opened from "Apply k", which goes away with the first file. Older too, by the code.
- [ ] B05: two files after each other in the real app.
