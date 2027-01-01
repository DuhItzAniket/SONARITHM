# 2026-12-28: Descriptions that tell the data (C05-T05)

> **Date(s):** 2026-12-27 to 28. **Phase:** C05. **Author:** C05-T05 session, written by an AI agent, not yet reviewed.
> **Related:** [07 ECHOMETRIC](../../architecture/07-engines.md), F-207, [F-370 and F-371](../../research-paper/findings-log.md)

## Context and phase

`describe()` told the sound (the highest pitch in hertz) in English sentences written in Rust, and nothing about the data. C05-T05 asks for L1 and L2 from the catalogue, qualified by provenance, and for the structure of the fact list that D04 will phrase.

## What was done

- **ECHOMETRIC:** `describe::facts` computes a fact list, and `describe::Writer` words it with `describe.ftl`. The writer sees only the list.
- **Compiler:** `compile_with_inputs` hands over the expanded spec and the data. Before, both were dropped, so no statistic could be computed, and a spec with a template had no line about what its channels follow.
- **Facade, Python, CLI:** `describe()` and `description()` have new text; `facts()` and the `facts` key are new and experimental. The desktop app (`Builder::without_data`) and live windows keep no data, as before (PB-10).
- **AUDAXIS:** its conversion of day numbers to dates moved to `sonarithm-i18n`, because both engines need it.

## Decisions

| Decision | Why | Record |
|---|---|---|
| Outliers, changes of level, periods and the place of the largest rise only when `analysis.detect` names the detector | A description must not name an insight that the explorer does not have | Coordinator, 2026-12-27; 07 ECHOMETRIC |
| L1 names every transform and track filter | A mean of the rows a filter keeps is not the mean of the file | Coordinator, 2026-12-27 |
| A trend only when x strictly increases | In a heat map, or with several series in one, x starts again, and "rises overall" was wrong | 07 ECHOMETRIC |
| Correlation and crossings are not included | They need their own definitions | 07 ECHOMETRIC |

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| "0 outliers found" instead of "No outliers found" | In Rust, Fluent compares a number's options too, so `[0]` did not match a count with fixed digits; the JavaScript library matched it | Counts are passed with the default options; a test checks the sentence |
| The place "at column 0" fitted six cells of a heat map | x repeats | Such a place comes with the number of the row or value |
| A build did not see this branch's own function | The shared target folder held another worktree's library | F-370: every tracked source is touched before the first cargo command of a slot |

The wrong trend and the unclear place passed every test. They were found by reading the snapshots line by line, as they are read aloud.

## Measurements

| What | Value | Conditions | Logged in |
|---|---|---|---|
| The data a compile keeps for its description | 16.0 MB beside the source's 16.8 MB | 1 million rows of two numbers, a filter that keeps all rows; the size of the Arrow buffers, not of the process | 07 ECHOMETRIC |

## Not checked

- The desktop app and a screen reader: the app does not show these texts yet (C05-T11).
- The replication, golden-audio and WebAssembly checks, and the full workspace: they belong to the batch's run.

## Next steps

- [ ] C05-T11: the descriptions in the desktop app, with an IPC command.
- [ ] C05-T13: the true times of the rows of an unevenly spaced audification, which the text leaves out.
- [ ] F-371: a confidence column of nulls in JSON.
