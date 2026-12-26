# 2026-12-26: Numbers that could be read two ways (A04, B06)

> **Date(s):** 2026-12-26. **Phase:** A04, B06. **Author:** maintenance session, written by an AI agent, not yet reviewed.
> **Related:** [F-254, F-255](../../research-paper/findings-log.md), [10 §2](../../architecture/10-ingestion-and-extraction.md), [RFC-0008 §13](../../rfcs/0008-value-based-data-fingerprint.md)

## Context and phase

- `1,234` in a file separated by semicolons was read as 1234, with no warning, although it is as likely 1.234.
- Branch `ambiguous-thousands`, from `stream-csv-columns`. The code was written without compiling it, because another lane had the builder; it was built and tested the same day, after it was joined into `next-batch`.

## What was done

- The CSV reader keeps such a column as text, with `SNR-DATA-038`. A followed file does the same, and the user is told once.
- The desktop app names the columns when a file is opened or relinked, and says what to write in the file.
- A project that links such a file says why its data is unavailable, instead of that the file has changed.
- The compiler gives a spec's CSV options to the reader. Until now it ignored them, so no advice about an option could work.

## Decisions

| Decision | Why | Record |
|---|---|---|
| Text, not a guess | no value is better than one that is 1,000 times too large | 10 §2; approved by the coordinator under the owner's delegation |
| `decimalComma: false` differs from leaving it out | a file with real thousands separators needs a way to say so | ADR-0021, amendment 2026-12-26; confirmed by the coordinator under the owner's delegation |
| A third relink reason, `readDifferently` | a file that is the same must not be called changed | RFC-0008 §13, ADR-0017; approved the same way |
| A fourth, `unchanged`, for a file that was missing and is back | the dialog said that it had changed | RFC-0008 §14, ADR-0017; approved the same way |
| A live value with an unsettled comma, in a column known as numbers, is missing | the stream's columns are fixed, so it cannot become text | 07 |

## Checked

| Check | Result |
|---|---|
| The three `f_254_…` and `f_255_…` tests | Fail on ab95cbb1, before the fix; pass from 9e93bdfc on |
| Fuzz targets `csv_read` and `stream_line` (9e93bdfc) | No crash |
| Workspace tests, Clippy, docs, codegen, codes (9573900a, Windows) | Pass; the hand-written lines in `protocol.ts` and `error-codes.md` are what the generators write |
| The real app and the command line (9573900a, Windows) | Pass; one gap, below |

- The gap: a project saved by this version, with such a file linked, opens without the warning. Left as it is for v0.4.0 (coordinator), and in the known issues.

## Findings to log

- F-254 and F-255, logged.

## Next steps

- [x] With the builder: the tests before and after the fix, Clippy, docs, codes, codegen and fuzzing (see Checked).
- [ ] After v0.4.0: say `SNR-DATA-038` also when a project opens a linked file with such a column.
- [ ] After v0.4.0: ask "Does 1,234 mean 1234 or 1.234?" when a file opens, and split `10:00;21,5` at the semicolon. Both are in the known issues.
- [ ] `sheet` and the options of JSON and spreadsheet sources (F-255).
