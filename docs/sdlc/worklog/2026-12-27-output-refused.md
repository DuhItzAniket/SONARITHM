# 2026-12-27: An output that cannot be used is refused in words

> **Date(s):** 2026-12-27. **Phase:** B01 (T08), B05. **Author:** B05 UI session, written by an AI agent.
> **Related:** [worklog conventions](README.md), [F-304](../../research-paper/findings-log.md), [the pause that is said](2026-12-27-output-choice.md)

## Goals

- Say why nothing changes when a person chooses an output that was unplugged after Preferences opened.

## What was done

- Preferences shows the refusal under the select and the announcer says it. The old choice stays, and the output that is gone leaves the list.
- The mock host can unplug an output and refuses it as the app core does.
- Four browser tests in Chromium: unplugged, refused for another reason and tried again, refused after the dialog closed, and refused after another output was chosen.

## Decisions

| Decision | Why | Record |
|---|---|---|
| The page writes the words, not the app core | The app core's message holds the device's ID, which means nothing to a person | no ADR needed: local choice |
| "No longer available" only when the fresh list lacks the output | For other refusals the reason is not known, so the message says only that the switch failed | no ADR needed: local choice |
| The select is not marked invalid; the words describe it once the focus has left it | The choice it shows is valid. Some screen readers read a changed description again, right after the announcement (F-294) | no ADR needed: local choice |
| Only the last choice's refusal is said | An earlier one no longer matters, and would name the wrong output as the one that stays | no ADR needed: local choice |

## Next steps

- [ ] Firefox and WebKit: run only in the full suites.
- [ ] Unplug a real device with the dialog open, with a screen reader. This needs a person and a headset.
