// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The structure check that runs before rustysynth sees a file (C04-T04, 12 §6).
//!
//! rustysynth 1.3.8 trusts an SF2 file's declared sizes and indices. It allocates a
//! buffer of each chunk's declared size before reading it, so a 12-byte file that claims a
//! 4 GiB chunk aborts the process on allocation failure, and it indexes zones and
//! generators by the file's bag indices without bounds checks, so a bad index panics. This
//! module walks the file the way rustysynth reads it (RIFF `sfbk`, then the `INFO`, `sdta`
//! and `pdta` lists in that order, sub-chunks back to back with no padding) and refuses,
//! before any allocation sized by the file:
//!
//! - a chunk whose declared size runs past its list or the file, or sub-chunks that do not
//!   fill their list exactly (rustysynth would read on into the next list);
//! - an id rustysynth does not read in that list, or an `ifil` or `iver` chunk whose size
//!   is not 4 (rustysynth reads 4 bytes whatever the size says);
//! - record lists whose sizes are not whole records or that lack their terminal record;
//! - bag indices that decrease or point past their lists, which rustysynth would index
//!   out of bounds;
//! - counts above the [`Budgets`](super::Budgets).
//!
//! It is stricter than rustysynth in one way only: sub-chunks must tile their list
//! exactly, as SF2 2.01 requires. Every allocation rustysynth then makes is bounded by the
//! file's length.

use super::Budgets;

/// Why a file failed the structure check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ScanError {
    /// Not an SF2 file rustysynth can read safely.
    Malformed(String),
    /// Over a budget; the message names it.
    Budget(String),
}

/// The record sizes of the `pdta` lists (SF2 2.01 §7).
const PHDR: usize = 38;
const BAG: usize = 4;
const GEN: usize = 4;
const INST: usize = 22;
const SHDR: usize = 46;

/// The `INFO` sub-chunks rustysynth reads.
const INFO_IDS: [&[u8; 4]; 11] = [
    b"ifil", b"isng", b"INAM", b"irom", b"iver", b"ICRD", b"IENG", b"IPRD", b"ICOP", b"ICMT",
    b"ISFT",
];

/// One chunk: its id and body.
struct Chunk<'a> {
    id: [u8; 4],
    body: &'a [u8],
}

/// The chunk starting at `at` in `bytes` and the offset after it, if its header and
/// declared body fit.
fn chunk_at(bytes: &[u8], at: usize) -> Option<(Chunk<'_>, usize)> {
    let header = bytes.get(at..at.checked_add(8)?)?;
    let id: [u8; 4] = header.get(0..4)?.try_into().ok()?;
    let size: [u8; 4] = header.get(4..8)?.try_into().ok()?;
    let size = usize::try_from(u32::from_le_bytes(size)).ok()?;
    let start = at.checked_add(8)?;
    let end = start.checked_add(size)?;
    let body = bytes.get(start..end)?;
    Some((Chunk { id, body }, end))
}

/// The sub-chunks of a list body (after its 4-byte type), which must fill it exactly.
fn sub_chunks<'a>(body: &'a [u8], list: &str) -> Result<Vec<Chunk<'a>>, ScanError> {
    let mut chunks = Vec::new();
    let mut at = 0;
    while at < body.len() {
        let Some((chunk, next)) = chunk_at(body, at) else {
            return Err(malformed(format!(
                "a chunk in the `{list}` list runs past the end of the list"
            )));
        };
        chunks.push(chunk);
        at = next;
    }
    Ok(chunks)
}

/// The `LIST` chunk of type `kind` at `at`, with its sub-chunks and the offset after it.
fn list_at<'a>(
    bytes: &'a [u8],
    at: usize,
    kind: &[u8; 4],
) -> Result<(Vec<Chunk<'a>>, usize), ScanError> {
    let name = String::from_utf8_lossy(kind).into_owned();
    let Some((chunk, next)) = chunk_at(bytes, at) else {
        return Err(malformed(format!(
            "the `{name}` list is missing or runs past the end of the file"
        )));
    };
    if chunk.id != *b"LIST" || chunk.body.get(0..4) != Some(&kind[..]) {
        return Err(malformed(format!(
            "the `{name}` list was not found where expected"
        )));
    }
    let body = chunk.body.get(4..).unwrap_or_default();
    Ok((sub_chunks(body, &name)?, next))
}

fn malformed(message: String) -> ScanError {
    ScanError::Malformed(message)
}

/// Checks `bytes` against rustysynth's reading order and against `budgets`.
pub(crate) fn scan(bytes: &[u8], budgets: &Budgets) -> Result<(), ScanError> {
    if bytes.len() > budgets.max_file_bytes {
        return Err(ScanError::Budget(format!(
            "the file is {} bytes; the limit is {} bytes",
            bytes.len(),
            budgets.max_file_bytes
        )));
    }
    if bytes.get(0..4) != Some(&b"RIFF"[..]) || bytes.get(8..12) != Some(&b"sfbk"[..]) {
        return Err(malformed(
            "the file does not start with a RIFF `sfbk` header".to_owned(),
        ));
    }
    let (info, next) = list_at(bytes, 12, b"INFO")?;
    check_info(&info)?;
    let (sdta, next) = list_at(bytes, next, b"sdta")?;
    check_sdta(&sdta)?;
    let (pdta, _) = list_at(bytes, next, b"pdta")?;
    check_pdta(&pdta, budgets)
}

fn check_info(chunks: &[Chunk<'_>]) -> Result<(), ScanError> {
    for chunk in chunks {
        if !INFO_IDS.contains(&&chunk.id) {
            return Err(malformed("the `INFO` list has an unknown chunk".to_owned()));
        }
        if (chunk.id == *b"ifil" || chunk.id == *b"iver") && chunk.body.len() != 4 {
            return Err(malformed(
                "a version chunk in the `INFO` list is not 4 bytes long".to_owned(),
            ));
        }
    }
    Ok(())
}

fn check_sdta(chunks: &[Chunk<'_>]) -> Result<(), ScanError> {
    let mut samples = 0;
    for chunk in chunks {
        match &chunk.id {
            b"smpl" => {
                samples += 1;
                if !chunk.body.len().is_multiple_of(2) || chunk.body.len() < 4 {
                    return Err(malformed(
                        "the sample data is not whole 16-bit samples".to_owned(),
                    ));
                }
            }
            b"sm24" => {}
            _ => return Err(malformed("the `sdta` list has an unknown chunk".to_owned())),
        }
    }
    if samples == 1 {
        Ok(())
    } else {
        Err(malformed(
            "the file needs exactly one block of sample data".to_owned(),
        ))
    }
}

/// The `pdta` record lists, the last of each id winning as in rustysynth.
#[derive(Default)]
struct Pdta<'a> {
    phdr: Option<&'a [u8]>,
    pbag: Option<&'a [u8]>,
    pgen: Option<&'a [u8]>,
    inst: Option<&'a [u8]>,
    ibag: Option<&'a [u8]>,
    igen: Option<&'a [u8]>,
    shdr: Option<&'a [u8]>,
}

fn check_pdta(chunks: &[Chunk<'_>], budgets: &Budgets) -> Result<(), ScanError> {
    let mut lists = Pdta::default();
    for chunk in chunks {
        let slot = match &chunk.id {
            b"phdr" => &mut lists.phdr,
            b"pbag" => &mut lists.pbag,
            b"pgen" => &mut lists.pgen,
            b"inst" => &mut lists.inst,
            b"ibag" => &mut lists.ibag,
            b"igen" => &mut lists.igen,
            b"shdr" => &mut lists.shdr,
            b"pmod" | b"imod" => continue,
            _ => return Err(malformed("the `pdta` list has an unknown chunk".to_owned())),
        };
        *slot = Some(chunk.body);
    }
    let phdr = records(lists.phdr, PHDR, 2, "phdr")?;
    let pbag = records(lists.pbag, BAG, 2, "pbag")?;
    let pgen = records(lists.pgen, GEN, 1, "pgen")?;
    let inst = records(lists.inst, INST, 2, "inst")?;
    let ibag = records(lists.ibag, BAG, 2, "ibag")?;
    let igen = records(lists.igen, GEN, 1, "igen")?;
    let shdr = records(lists.shdr, SHDR, 1, "shdr")?;

    budget("presets", phdr.len() - 1, budgets.max_presets)?;
    budget("instruments", inst.len() - 1, budgets.max_instruments)?;
    budget("zones", pbag.len().max(ibag.len()), budgets.max_zones)?;
    budget(
        "generators",
        pgen.len().max(igen.len()),
        budgets.max_generators,
    )?;
    budget("samples", shdr.len() - 1, budgets.max_samples)?;

    // A preset's zones are its bag indices up to the next preset's: they must not
    // decrease, and the terminal record's must leave the terminal bag out (rustysynth
    // slices the zones, which exclude it, with them). Likewise for instruments, and for
    // each bag's generator indices (the generators exclude the terminal generator).
    indices(&phdr, 24, pbag.len() - 1, "phdr")?;
    indices(&inst, 20, ibag.len() - 1, "inst")?;
    indices(&pbag, 0, pgen.len() - 1, "pbag")?;
    indices(&ibag, 0, igen.len() - 1, "ibag")?;
    Ok(())
}

/// The records of a list of `size`-byte records, which must exist and hold at least
/// `min` records.
fn records<'a>(
    list: Option<&'a [u8]>,
    size: usize,
    min: usize,
    name: &str,
) -> Result<Vec<&'a [u8]>, ScanError> {
    let Some(list) = list else {
        return Err(malformed(format!("the `{name}` chunk is missing")));
    };
    if !list.len().is_multiple_of(size) || list.len() / size < min {
        return Err(malformed(format!(
            "the `{name}` chunk is not a list of whole records"
        )));
    }
    Ok(list.chunks_exact(size).collect())
}

fn budget(what: &str, count: usize, max: usize) -> Result<(), ScanError> {
    if count > max {
        Err(ScanError::Budget(format!(
            "the file has {count} {what}; the limit is {max}"
        )))
    } else {
        Ok(())
    }
}

/// Checks that the `u16` at `offset` in each record never decreases and is at most `max`.
fn indices(records: &[&[u8]], offset: usize, max: usize, name: &str) -> Result<(), ScanError> {
    let mut previous = 0;
    for record in records {
        let index = record
            .get(offset..offset + 2)
            .and_then(|b| <[u8; 2]>::try_from(b).ok())
            .map_or(usize::MAX, |b| usize::from(u16::from_le_bytes(b)));
        if index < previous || index > max {
            return Err(malformed(format!(
                "the `{name}` chunk has an index out of order or out of range"
            )));
        }
        previous = index;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sf2::sine_sf2;

    #[test]
    fn the_fixture_passes() {
        assert_eq!(
            scan(&sine_sf2(48_000, 440.0, 11), &Budgets::DEFAULT),
            Ok(())
        );
    }

    #[test]
    fn every_truncation_is_refused_without_panicking() {
        let bytes = sine_sf2(48_000, 440.0, 11);
        for len in 0..bytes.len() {
            assert!(
                scan(&bytes[..len], &Budgets::DEFAULT).is_err(),
                "length {len}"
            );
        }
    }

    #[test]
    fn a_huge_declared_size_is_refused() {
        let mut bytes = sine_sf2(48_000, 440.0, 11);
        // The INFO list's size field.
        bytes[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(matches!(
            scan(&bytes, &Budgets::DEFAULT),
            Err(ScanError::Malformed(_))
        ));
    }

    #[test]
    fn the_file_size_budget_is_checked_first() {
        let budgets = Budgets {
            max_file_bytes: 16,
            ..Budgets::DEFAULT
        };
        assert!(matches!(
            scan(&sine_sf2(48_000, 440.0, 11), &budgets),
            Err(ScanError::Budget(_))
        ));
    }
}
