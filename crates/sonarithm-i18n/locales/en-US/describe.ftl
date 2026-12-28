# SPDX-FileCopyrightText: 2026 SONARITHM contributors
# SPDX-License-Identifier: MIT OR Apache-2.0

### Descriptions of a sonification (C05-T05; A11Y-02; docs/architecture/07-engines.md,
### ECHOMETRIC). One message is one line, read in order by a screen reader. $series is the
### name of a series and $field the name of a field: both are data. Values arrive with
### their unit ("28.7 degrees Celsius"), places as describe-place or a category's name, and
### $qualifier as describe-qualifier. $qualified is yes when the values behind a line are
### estimates or computed: such a line never stands without its qualifier (03 §4 rule 3).

# In place of a line whose text could not be made, for whatever reason.
describe-not-worded = One line of this description could not be put into words.

## L1: what is encoded, and how

describe-title =
    { $title }: { $count ->
        [one] { $count } series
       *[other] { $count } series
    }, { $length }, { $mode ->
        [presentation] presentation
        [monitoring] monitoring
       *[analysis] analysis
    } mode.

# The spec author's own words.
describe-author = { $text }

# An experiment that is on (RFC-0006 §4). $summary is the fallback for a new experiment.
describe-experiment =
    { $experiment ->
        [lowConfidenceTimbre] Experimental: low-confidence timbre is on. Estimated values sound darker, more so at lower confidence; speech still says which values are estimates.
       *[other] Experimental: { $summary }.
    }

# What was done to the data before it is played and described. $expr is an expression from
# the spec, $field a field, both data; $rowsBefore and $rowsAfter count rows.
describe-steps =
    The values described are those after { $count ->
        [one] { $count } data step
       *[other] { $count } data steps
    }, not those of the source.
describe-step =
    Step { $index }: { $op ->
        [filter] only the rows where { $expr } are kept, { $rowsAfter } of { $rowsBefore }
        [sort] the rows are sorted by { $field }
        [aggregate] the rows are summarized in groups, from { $rowsBefore } to { $rowsAfter }
        [bin] { $field } is divided into bins
        [smooth] { $field } is smoothed
        [resample] the rows are resampled to even steps of { $field }, from { $rowsBefore } to { $rowsAfter }
        [normalize] { $field } is normalized
       *[derive] { $field } is computed as { $expr }
    }.
describe-track-filter = { $series }: only the rows where { $expr } are played and described.

describe-x-axis =
    { $qualified ->
        [yes] The x axis is { $field }, from { $from } to { $to }, { $qualifier }.
       *[no] The x axis is { $field }, from { $from } to { $to }.
    }
describe-x-axis-categories =
    The x axis is { $field }, with { $count ->
        [one] { $count } category
       *[other] { $count } categories
    }{ $qualified ->
        [yes] , { $qualifier }
       *[no] { "" }
    }.

# What a series sounds as.
describe-tones =
    { $count ->
        [one] { $count } tone
       *[other] { $count } tones
    }
describe-glides =
    { $count ->
        [one] { $count } glide
       *[other] { $count } glides
    }
describe-tones-and-glides = { $tones } and { $glides }
describe-audified = the data played as a waveform
describe-sounds = { $series }: { $sounds }, heard from { $from } to { $to }.
describe-no-sounds = { $series }: no sounds.

# What a channel follows. $low and $high are the pitch range.
describe-channel =
    { $series }: { $channel ->
        [pitch] pitch follows
        [duration] the length of each tone follows
        [taps] the number of taps follows
        [loudness] loudness follows
        [pan] the stereo position follows
        [timbre] timbre follows
        [brightness] brightness follows
        [rate] the rate follows
       *[density] the density follows
    } { $field }.
describe-pitch =
    { $polarity ->
        [positive] { $series }: pitch follows { $field }, from { $low } to { $high }; higher values sound higher.
        [negative] { $series }: pitch follows { $field }, from { $low } to { $high }; higher values sound lower.
       *[other] { $series }: pitch follows { $field }, from { $low } to { $high }.
    }

## Parts of the L2 lines

# A place on an x axis of numbers: "Day 3".
describe-place = { $field } { $x }
# A place without an x axis: the number of its row in the table, from 1.
describe-place-row = row { $index }
# The same when the data are no longer the source's rows: its place in the series, from 1.
describe-place-nth = value { $index }

# A place that several values share, with the number of the one that is meant:
# "Month 9, row 26".
describe-place-with-number = { $x }, { $index }

# What kind of values a line rests on. $what is announce-provenance: "estimated from a
# chart image". $share is one (a single value), all or some.
describe-qualifier =
    { $share ->
        [one] { $what }
        [all] all values { $what }
       *[some] { $estimated } of { $of } values { $what }
    }
describe-qualifier-confidence =
    { $share ->
        [one] { $qualifier }, confidence { $confidence }
       *[other] { $qualifier }, median confidence { $confidence }
    }
# Values of several kinds that are not stated plainly.
describe-several-kinds = estimated or computed

## L2: statistics and trends

describe-values =
    { $series }: { $values ->
        [one] { $values } value
       *[other] { $values } values
    }{ $missing ->
        [0] { "" }
       *[other] , { $missing } missing
    }{ $qualified ->
        [yes] ; { $qualifier }
       *[no] { "" }
    }.
describe-minimum = Minimum of { $series }: { $value } at { $x }{ $heard ->
        [no] { "" }
       *[other] , heard at { $heard }
    }{ $qualified ->
        [yes] , { $qualifier }
       *[no] { "" }
    }.
describe-maximum = Maximum of { $series }: { $value } at { $x }{ $heard ->
        [no] { "" }
       *[other] , heard at { $heard }
    }{ $qualified ->
        [yes] , { $qualifier }
       *[no] { "" }
    }.
# $spread is the standard deviation, or no for a single value.
describe-average = Mean of { $series }: { $mean }; median { $median }{ $spread ->
        [no] { "" }
       *[other] ; standard deviation { $spread }
    }{ $qualified ->
        [yes] ; { $qualifier }
       *[no] { "" }
    }.
describe-mode = Most frequent value of { $series }: { $value }, { $count } times{ $qualified ->
        [yes] ; { $qualifier }
       *[no] { "" }
    }.

# A series without a change of direction.
describe-trend =
    { $direction ->
        [rising] { $series } rises from { $from } at { $start } to { $to } at { $end }
        [falling] { $series } falls from { $from } at { $start } to { $to } at { $end }
       *[flat] { $series } has no clear rise or fall, from { $from } at { $start } to { $to } at { $end }
    }{ $qualified ->
        [yes] ; { $qualifier }
       *[no] { "" }
    }.
# A series that changes direction $count times.
describe-trend-turns =
    { $series } changes direction { $count ->
        [one] once
       *[other] { $count } times
    } and { $direction ->
        [rising] rises overall
        [falling] falls overall
       *[flat] ends near where it starts
    }, from { $from } at { $start } to { $to } at { $end }{ $qualified ->
        [yes] ; { $qualifier }
       *[no] { "" }
    }.
describe-largest-change =
    { $direction ->
        [falling] Largest fall
       *[rising] Largest rise
    } of { $series }: from { $from } at { $start } to { $to } at { $end }{ $qualified ->
        [yes] ; { $qualifier }
       *[no] { "" }
    }.
describe-lowest-confidence = The confidence in { $series } is lowest around { $x }, median { $confidence }.

## L2: what the detectors of the spec found

describe-outliers =
    { $count ->
        [0] No outliers found in { $series }
        [one] { $count } outlier found in { $series }
       *[other] { $count } outliers found in { $series }
    }{ $qualified ->
        [yes] ; { $qualifier }
       *[no] { "" }
    }.
describe-outliers-too-few = { $series } has too few values to look for outliers; at least { $count } are needed.
describe-outlier = Outlier of { $series }: { $value } at { $x }{ $heard ->
        [no] { "" }
       *[other] , heard at { $heard }
    }{ $qualified ->
        [yes] , { $qualifier }
       *[no] { "" }
    }.
# F-207: the detector has no values on both sides of the first and the last one.
describe-outlier-ends = The first and last values of a series are never judged as outliers.
describe-change-points =
    { $count ->
        [0] No changes of level found in { $series }
        [one] { $count } change of level found in { $series }
       *[other] { $count } changes of level found in { $series }
    }{ $qualified ->
        [yes] ; { $qualifier }
       *[no] { "" }
    }.
describe-change-point = Change of level in { $series } at { $x }, to a mean of { $value }{ $qualified ->
        [yes] ; { $qualifier }
       *[no] { "" }
    }.
describe-period = { $series } repeats about every { $count } values{ $qualified ->
        [yes] ; { $qualifier }
       *[no] { "" }
    }.
describe-no-period = No repeating pattern found in { $series }{ $qualified ->
        [yes] ; { $qualifier }
       *[no] { "" }
    }.
