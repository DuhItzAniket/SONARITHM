# SPDX-FileCopyrightText: 2026 SONARITHM contributors
# SPDX-License-Identifier: MIT OR Apache-2.0

### Fixes for the perceptual lint's findings (ECHOMETRIC, ADR-0032; C05-T11, FR-083).
### A fix's name says what is true after it, and with it what is lost. It stands in "Fix: …" on
### a button and in "Fixed: …" when it is done (ui.ftl), so it is no sentence of its own and
### names no action. $kind says where a value comes from: "default", the listener's "profile" or the project's
### ("project"). $track and $name are data.

# SDR-17: the static reference tone at $value goes.
fix-reference = a reference tone that follows the highest and lowest values, instead of the fixed tone at { $value }

# SDR-08: the range the spec sets goes; $low to $high is what holds then.
fix-pitch-range =
    pitch range back to { $kind ->
        [profile] your profile's
        [project] the project profile's
       *[default] the default
    } ({ $low } to { $high } hertz)

# SDR-27.
fix-pan = no pan for { $track }, because it repeats the pitch

# SDR-19: how long it plays then, and how long now ($from).
fix-pace =
    pace back to { $kind ->
        [profile] your profile's
        [project] the project profile's
       *[default] the default
    } ({ $seconds ->
        [one] { $seconds } second
       *[other] { $seconds } seconds
    } of sound instead of { $from })

# The same when nothing is compiled, so how long it plays now is not known.
fix-pace-only =
    pace back to { $kind ->
        [profile] your profile's
        [project] the project profile's
       *[default] the default
    } ({ $seconds ->
        [one] { $seconds } second
       *[other] { $seconds } seconds
    } of sound)

## Beside a finding whose value the spec does not set, so there is nothing in it to fix.
finding-pace-from =
    This pace comes from { $kind ->
        [project] the project's profile
       *[profile] your profile
    }, { $name }.
finding-pitch-range-from =
    This pitch range comes from { $kind ->
        [project] the project's profile
       *[profile] your profile
    }, { $name }.
