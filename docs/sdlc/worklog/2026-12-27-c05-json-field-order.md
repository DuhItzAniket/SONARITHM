# 2026-12-27: fields of a JSON stream in the order they are sent (C05-T15)

> **Date(s):** 2026-12-27. **Phase:** C05. **Author:** maintenance session, written by an AI agent, not yet reviewed.
> **Related:** [07, stream adapters](../../architecture/07-engines.md) · [ADR-0017, "Listen live"](../../decisions/0017-ipc-protocol-v1.md)

## Context and phase

- The fields of a JSON stream were sorted by name, so "Listen live" suggested the first one of the alphabet. For `{"time", "temp", "hum"}` that was `hum`.
- The branch waits until v0.4.0 is released.

## What was done

- **The order is kept.** `decode::json_message` reads an object and the order of its names in one pass, and `MessageSchema::from_message` takes that order. It holds for WebSocket, MQTT, serial lines and followed files of JSON lines. `serde_json`'s `preserve_order` stays off, so no other JSON file changes.
- **Numbered fields.** A sender that sorts its fields as text sends `s1`, `s10`, `s2`. Such a series goes by number; the other fields keep their places. A series in any other order stays as it was sent.
- **A field that has not changed yet is not suggested** while any other field but the time has changed. If it is alone, or beside the time only, it still is: a steady sensor can then be listened to without choosing by hand.
- `sonarithm-stream` now names `serde` as a dependency. The workspace uses it already, and `serde_json` brings it.

## What does not change

A spec's own `schema` keeps its columns in name order, and OSC and lines of numbers keep `v0`, `v1`, …. Specs and Scores name their fields, so the order of the columns does not reach them.

## Next steps

- [ ] After v0.4.0: join the branch, and add an entry to the changelog of the next version.
