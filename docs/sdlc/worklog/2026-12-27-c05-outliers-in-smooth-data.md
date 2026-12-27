# 2026-12-27: Outliers in smooth data and live alarms (C05)

> **Date(s):** 2026-12-27. **Phase:** C05. **Author:** ECHOMETRIC session, written by an AI agent, not yet reviewed.
> **Related:** [F-320](../../research-paper/findings-log.md), [ADR-0031](../../decisions/0031-echometric-numerics.md), [keyboard §9.1](../../design/keyboard-and-navigation.md)

## Context and phase

- In a live wave an alarm named an ordinary value, and a true second spike was not announced. Branch `outliers-scale`, from 2b07c571.

## What was done

- The fault was reproduced with the recorded rows. Seven scales were compared on sliding windows of 40 kinds of made data, and by the spikes they find.
- The detector's scale is the larger of the MAD and the usual smaller step to a neighbour, and it uses two windows. Rounded readings are judged as such. A live alarm needs a robust z-score of 5.
- A first version had two more rules, no late alarms and neighbours as one event on still data. A reader who had not seen the numbers found that they lost true alarms and made false ones. They were dropped, the step was defined anew, and each case of the review is a test. A second reader found no serious fault, but limits that the texts did not name; they are in ADR-0031 now.

## Decisions

| Decision | Why | Record |
|---|---|---|
| The usual step in the scale | it is not small where the MAD is | ADR-0031 |
| A stricter alarm, decided in the Score | false alarms cost trust; the same data give the same Score | keyboard §9.1, RFC-0009 |
| No memory of what was announced | the detector depends on its window alone | ADR-0031, known limit |

## Next steps

- [x] B05: the recorded wave replayed in the real app: two alarms, both for a spike (F-320).
- [ ] TODO(verify): read Pearson et al. (2016), of which only search extracts were read.
- [ ] Try it on real live data; all rates are from made series.
