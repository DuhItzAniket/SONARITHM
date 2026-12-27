# 2026-12-27: "New function…" says that it is computing, and what it found first

> **Date(s):** 2026-12-27. **Phase:** C03 (C03-T08b). **Author:** Lane U session, written by an AI agent, not yet reviewed.
> **Related:** [keyboard §5.13](../../design/keyboard-and-navigation.md), [ADR-0017 "Functions"](../../decisions/0017-ipc-protocol-v1.md#functions), [the limits of the search](2026-12-27-c03-function-limits.md)

## Context and phase

B05's run in the real app: a costly function computes for seconds without a word, and what is said then begins with the whole expression, up to 1,024 characters, before the counts.

## Can the page speak during the wait?

Read in the code, not tried in the real app. `ipc_dispatch` is `#[tauri::command(async)]`, so `function_open` runs on Tauri's worker pool, not on the window's thread. The page keeps running: its timers fire and it can write its live regions. The native announcer route is a command of its own that does not take the app core's lock. The lock is held for the whole computation, so every other command waits: playing, stopping, moving the cursor, the check of an expression.

## What was done

- **The wait:** when Open has not finished one second after it was pressed, the check of the expression included, "Computing the function…" is announced once, politely, and shown in the dialog. It is no live region and describes no field, so it comes by one route (F-294). It is said also when the dialog was closed meanwhile, because the function still opens.
- **The summary to announce:** `Function::spoken` and `FunctionInfo.spoken`. What was found comes first, then the expression, the domain and the samples. The sentence to read (`summary`), in the Inspector, the command line and Python, is unchanged.
- **A long expression:** more than 60 characters are cut, and the text says "shortened" before the expression starts.

## Decisions

- One second and 60 characters are ours (INFER).
- The cut is at the last `+`, `-`, `*` or `/` outside parentheses within the 60 characters; else at the last place inside them or before a power; else at the first place after. So no number and no name is cut, and an expression with no such place is said whole.
- A field of its own in the protocol, so that the UI does not take a sentence apart.

## Checks

- Browser tests of functions in Chromium and WebKit: 21 pass in each, five of them new (a check that waits; said once and shown; nothing for a fast function; said after the dialog was closed; a refusal shown, or said when the dialog was closed). They ran with hand-written generated types, because codegen needs a build.
- An independent review read the uncompiled Rust and found no fault in it. In the dialog it found two, now fixed: the second was counted only after the check, and an earlier refusal stayed beside "Computing the function…".
- Unit tests of the desktop app (275) and the four packages, types and lint pass.
- **Not run:** the Rust, which was written without a build, and its tests; Firefox; the real app; a screen reader.

## Next steps

- [x] B05: both texts in the real app on Windows (462ce430), with a function of 8.3 s in a debug build. The page does speak during the wait: 1.1 s after Open.
- [ ] Hear both texts with a screen reader (HP-22), with a function that really takes seconds.
- [ ] Making a function's sound and opening a project with one compute as long, and say nothing meanwhile.
- [ ] The names of the chart explorer, the table and the points hold a function's whole expression.
