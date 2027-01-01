# SPDX-FileCopyrightText: 2026 SONARITHM contributors
# SPDX-License-Identifier: MIT OR Apache-2.0

### Mapping suggestions (NUMISONA; docs/architecture/07-engines.md, C05-T09; FR-132).
### A suggestion has a title, one or more sentences that say why, and one or more options.
### Never call a suggestion the best one: the rules do not say so. $field and $concept are
### data; $rules lists the design rules of the direction, such as "SDR-14, SDR-11".

## A field with numbers that no track plays.
suggest-play-title = Play { $field } as pitch
suggest-play-reason = { $field } holds numbers that no track plays. Pitch is the main channel for values and trends, in equal steps to the ear (SDR-07, SDR-09).
# The order the points play in: $x is the field along time.
suggest-play-along = The points play in the order of { $x } (A11Y-13).
# The direction that the spec's "auto" takes for this field.
suggest-play-direction =
    { $polarity ->
        [negative] Higher values sound lower
       *[positive] Higher values sound higher
    } ({ $rules }).
suggest-play-further = It plays at the same time as the tracks there are (SDR-26).

## A field whose concept listeners disagree on.
suggest-direction-title = Choose the direction of { $field }
suggest-direction-reason = Listeners do not agree on whether more { $concept } should sound higher or lower, so the choice is yours ({ $rules }).
# How many listeners of a study heard it which way.
suggest-direction-votes = In a study, higher values sounded higher to { $votesUp } listeners, lower to { $votesDown }, and neither to { $votesNone }.
suggest-direction-unstudied = No study that we know of has asked listeners about it.

## A track that mixes the categories of a field.
suggest-split-title = Play each { $field } as its own series
suggest-split-reason =
    { $count ->
        [one] { $field } has { $count } category
       *[other] { $field } has { $count } categories
    }, and one track plays them all without telling them apart. Each gets a track of its own, with its own timbre and place (SDR-25, SDR-26).
suggest-split-carriers = In the chart explorer each is a series with a name, which can be heard alone, so timbre is not the only sign (A11Y-14).
suggest-split-scale = All of them share one pitch scale, so the same value has the same pitch in each.

## A bar chart's values, once more as the length of each tone.
suggest-duration-title = Repeat { $field } as the length of each tone
suggest-duration-reason = Each tone stands for one category. A second channel helps with reading single values (A11Y-13).

## Options, when a suggestion has more than one.
suggest-option =
    { $polarity ->
        [negative] Higher values sound lower
       *[positive] Higher values sound higher
    }

## Notes.
suggest-experimental = Experimental: this rests on an inference, not on a test with listeners.
suggest-order = Fields are in the order of the table, not in an order of importance.
suggest-left-out =
    { $count ->
        [one] { $count } more field with numbers is not listed
       *[other] { $count } more fields with numbers are not listed
    }: more than { $limit } series at once are expected to be hard to follow (SDR-26, an inference).
