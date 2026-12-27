//! Align unshifted external timed text to a trusted timeline for this source.
//! Compare subtitle occupancy at 100 ms resolution and
//! require a distinct correlation peak. Never scale time or change playback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubtitleCueTiming {
    pub start_ms: i64,
    pub end_ms: i64,
}

const GRID_MS: i64 = 100;
pub const MAX_SHIFT_MS: i64 = 60_000;
const WINDOW_MS: i64 = 120_000;
pub const MAX_EXTERNAL_CUES: usize = 20_000;
pub const MAX_REFERENCE_CUES: usize = 512;
const MIN_CUES: usize = 5;
const MAX_SOURCE_TIME_MS: i64 = 12 * 60 * 60 * 1000;
const PEAK_EXCLUSION_BINS: i64 = 2_000 / GRID_MS;

fn valid(cue: &SubtitleCueTiming) -> bool {
    cue.start_ms >= 0 && cue.end_ms > cue.start_ms && cue.end_ms <= MAX_SOURCE_TIME_MS
}

/// Positive means display the sidecar later. Compare against the raw cues;
/// the result is an absolute offset, not a delta to the current preference.
pub fn find_shift(external: &[SubtitleCueTiming], reference: &[SubtitleCueTiming]) -> Option<i64> {
    if !(MIN_CUES..=MAX_EXTERNAL_CUES).contains(&external.len())
        || !(MIN_CUES..=MAX_REFERENCE_CUES).contains(&reference.len())
        || !reference.iter().all(valid)
        || external.iter().filter(|c| valid(c)).count() < MIN_CUES
    {
        return None;
    }
    let first = reference.iter().map(|cue| cue.start_ms).min()? / GRID_MS * GRID_MS;
    let end = reference
        .iter()
        .map(|cue| cue.end_ms)
        .max()?
        .min(first + WINDOW_MS);
    // Distinct onsets in the same sampled window, not duplicate cue copies.
    let mut onsets: Vec<_> = reference
        .iter()
        .filter(|c| c.start_ms < end)
        .map(|c| c.start_ms / GRID_MS)
        .collect();
    onsets.sort_unstable();
    onsets.dedup();
    if onsets.len() < MIN_CUES {
        return None;
    }
    let mut target = vec![false; ((end - first + GRID_MS - 1) / GRID_MS) as usize];
    raster(&mut target, first, reference);
    let active: Vec<_> = target
        .iter()
        .enumerate()
        .filter_map(|(i, on)| on.then_some(i))
        .collect();
    if active.len() < 20 {
        return None;
    }

    let margin = (MAX_SHIFT_MS / GRID_MS) as usize;
    let mut sidecar = vec![false; target.len() + 2 * margin];
    raster(&mut sidecar, first - MAX_SHIFT_MS, external);
    let scores: Vec<usize> = (0..=2 * margin)
        .map(|index| {
            let start = 2 * margin - index;
            active.iter().filter(|&&i| sidecar[start + i]).count()
        })
        .collect();
    let (best, &score) = scores
        .iter()
        .enumerate()
        .max_by_key(|(index, score)| (**score, std::cmp::Reverse(index.abs_diff(margin))))?;
    // Some overlap is inevitable for dialogue. Require both a useful match
    // to the reference and a 1.3x lead over any peak at least two seconds away.
    let alternative = scores
        .iter()
        .enumerate()
        .filter(|(index, _)| index.abs_diff(best) > PEAK_EXCLUSION_BINS as usize)
        .map(|(_, score)| *score)
        .max()
        .unwrap_or(0);
    if score * 5 < active.len() * 3 || score * 10 < alternative * 13 {
        return None;
    }
    Some((best as i64 - margin as i64) * GRID_MS)
}

fn raster(grid: &mut [bool], start: i64, cues: &[SubtitleCueTiming]) {
    let limit = grid.len() as i64;
    for cue in cues.iter().filter(|c| valid(c)) {
        let from = (cue.start_ms - start).div_euclid(GRID_MS).clamp(0, limit) as usize;
        let to = (cue.end_ms - start + GRID_MS - 1)
            .div_euclid(GRID_MS)
            .clamp(0, limit) as usize;
        if from < to {
            grid[from..to].fill(true);
        }
    }
}
