# 2026-12-26: Followed CSV files keep their columns (B06)

> **Date(s):** 2026-12-26. **Phase:** B06. **Author:** maintenance session, written by an AI agent, not yet reviewed.
> **Related:** [F-253](../../research-paper/findings-log.md), [07, stream adapters](../../architecture/07-engines.md)

## Context and phase

- Lane U found, while building "Listen live", that a followed CSV file has no column names, so the setup would offer `v1`.
- Branch `stream-csv-columns`, from 18d88003. No code was compiled or run there, because another lane had the builder. AXONOTE's lane compiled it unchanged in next-batch-b the same day: the three F-253 tests fail on the old code and pass with the fix, and all 237 tests of `sonarithm-data` and `sonarithm-stream` pass after two small fixes (header detection, F-256, and the setup of one test).

## What was done

- `sonarithm_data::CsvLayout`: the file importer's rules for one line at a time.
- `sonarithm_stream::tail`: follows a file, learns its columns, and recognises a truncated or replaced one by the bytes read last.
- Serial lines: an empty cell keeps its place, and unreadable lines are counted.
- The app core says once when a followed file's columns have changed. The note under "File to follow" says what is read.
- `stream_line` fuzzes the reader too.

## Decisions

| Decision | Why | Record |
|---|---|---|
| Read the start of the file for its columns | the header has usually gone by when following starts | 07; approved by the coordinator under the owner's delegation |
| Recognise a file by its bytes, never by its identity | file systems reuse identities, and the bytes are read anyway | 07 |
| A decimal comma is an option of the crate only | the spec and the stream offer have no place for it; that needs an RFC | 07, v0.4.0 notes |

## Findings to log

- F-253 and F-256, logged.

## Next steps

- [x] The F-253 tests on the old and the new code, and all tests of both crates.
- [ ] The importer's own F-256 test; the `stream_line` fuzz target for some minutes.
- [ ] `StreamInfo.repaired`, on top of `live-stream-spec`, once part C has compiled.
- [x] Decide on a warning for values such as `1,234` in the importer and the stream: [approved the same day](2026-12-26-ambiguous-thousands.md).
- [ ] An RFC for CSV options on a stream source.
