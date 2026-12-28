# 2026-12-28: A confidence column without a value (F-371)

> **Date(s):** 2026-12-28. **Phase:** maintenance (A04's data layer). **Author:** C05-T05 session, written by an AI agent, not yet reviewed.
> **Related:** F-371 (on the C05-T05 branch), [F-372](../../research-paper/findings-log.md), [03 §4](../../architecture/03-data-model.md)

## What was done

- `sonarithm-data`: a reserved provenance column of nothing but nulls is read whatever its type. The check is in the one place that reads these columns, so files, data frames and live streams all have it.
- There are two reserved columns in a table, `__snr_conf` and `__snr_prov`. Both have the repair and a test.
- A table without rows is still judged by the type of the column. The first version read it as "only nulls" too, and the kept fuzz input `ipc-empty-union.arrow` caught that.

## For the CHANGELOG (Fixed)

- Data whose `__snr_conf` column has no value in any row, such as JSON with `"__snr_conf": null` everywhere, loads: no confidence is stated. It was refused with `SNR-DATA-041`.

## Next steps

- [ ] When this branch and C05-T05's are joined: F-371 says "Not repaired"; point it to F-372.
