# 2026-12-27: Values and a step for "New function…" (C03-T08)

> **Date(s):** 2026-12-27. **Phase:** C03. **Author:** CURVASONA session, written by an AI agent, not yet reviewed.
> **Related:** [ADR-0028](../../decisions/0028-function-expression-language.md), [ADR-0017 "Functions"](../../decisions/0017-ipc-protocol-v1.md#functions), [keyboard and navigation §5.13](../../design/keyboard-and-navigation.md)

## Context and phase

- The last open part of C03-T08's code. Local branch `function-variables`, from `batch/next` (becfb2c1). No IPC change: the commands took variables and a step already.

## What was done

- A name without a value: the reason, a button that sets one, and a field for it.
- "Sampling": a number of samples or a step in x.
- The summary, the announcement and the dataset's name have the values.
- The dialog keeps every digit of its numbers.

## Decisions

| Decision | Why | Record |
|---|---|---|
| A name gets a value only on request | taken for a number by itself, "pie*x" would open as another function, and nobody would hear the mistake | keyboard §5.13 |
| No list of variables to add to, name and delete | the names are in the expression already; a field comes and goes with its name | keyboard §5.13 |
| The value starts at 1, the step near a thousandth of the range | 1 changes the shape least; the step then gives about the usual 1,000 samples. Both INFER, ours | `variables.ts` |
| At most three values are said, more are counted | an announcement stays short; the Inspector has them all. INFER, ours | `SPOKEN_VALUES` |

## Findings to log

- F-325: the number fields of "New function…" rounded what was typed to three decimals without a word. Fixed here. The app's other number fields, some of which change data, are F-351 (PLOTSONA).

## Next steps

- [ ] HP-22: the dialog with NVDA and Narrator.
- [ ] B05: a function with a value and a step in the real app.
