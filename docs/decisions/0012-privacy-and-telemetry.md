---
status: accepted
date: 2026-10-18
decision-makers: ["@DuhItzAniket"]
---

# 0012 · No default telemetry; offline by default

## Context and problem statement

Users sonify research data, health data, financial data and personal data. Some are blind users who rely on the app being trustworthy without visually auditing network indicators. What is SONARITHM's network and telemetry posture?

## Decision drivers

* User trust and data protection (GDPR; the EDPB 2/2023 guidance extends consent requirements to device-side tracking).
* Research ethics: study data must stay under explicit consent.
* Supply-chain simplicity: no analytics SDKs.

## Considered options

* No telemetry; offline by default; per-action consent for any network feature
* Opt-out anonymous telemetry
* Opt-in telemetry following the Go model (collect locally, upload on opt-in)

## Decision outcome

Chosen option: **no telemetry and offline by default**. Every network feature (stream sources, update checks, model downloads, cloud AI) requires explicit consent and is visible in settings. If usage statistics are ever needed, they follow the **Go model** (local collection, explicit opt-in upload, field-level documentation) through a new ADR.

### Consequences

* Good: the strongest privacy stance; simpler compliance; no SDK dependencies.
* Bad: no usage data to guide product decisions. Mitigated by co-design studies, issue templates and opt-in surveys.

### Confirmation

From B01, a **network-deny integration test** runs the desktop app and CLI through standard workflows with networking blocked, and asserts no connection attempts. Release checklists verify that no new network call exists without a consent gate.

## Amendments

| Date | Change | Approved |
|---|---|---|
| 2026-12-07 | **Live MIDI and OSC output (C04-T06).** An OSC socket exists only after `OscSink::open`, which takes a `Consent` that a host makes only in direct response to an explicit user action: the CLI's `play --osc <address:port>`, or the desktop's consent prompt (C04-T09). There is no default destination; the destination is exactly what the user typed, as an IP address and port or `localhost:<port>`, and no host name is ever looked up (no DNS request). A host names a non-loopback destination back to the user ("over the network to …"), as B06-T06 does for network paths, and nothing is logged. MIDI ports are local devices, but they too open only on an explicit user action (`--midi-out`). No spec or project key opens a sink | Coordinator, under the owner's delegation (C04-T06 design review, 2026-12-07) |
| 2026-12-28 | **Live output in the desktop app (C04-T09b).** The consent prompt of the row above is `live_output_offer` with `live_output_open` ([ADR-0017 "Live output"](0017-ipc-protocol-v1.md#live-output)). The question names the address, and says "over the network" for every address that is not this computer. A MIDI port opens with the button beside the chosen port, without a second question. A port of a network MIDI driver can carry the notes on to other computers, which SONARITHM cannot see; the dialog says so. While an output is open, the Status region shows it, also with sonification off | Coordinator, under the owner's delegation, 2026-12-28 |
