use playback_engine::subtitles::*;
fn fixture() -> Vec<SubtitleCueTiming> {
    [
        (2_900, 3_600),
        (6_400, 7_400),
        (13_100, 14_500),
        (21_900, 22_400),
        (32_600, 34_300),
        (48_000, 50_200),
        (61_900, 62_700),
        (79_200, 80_300),
    ]
    .into_iter()
    .map(|(start_ms, end_ms)| SubtitleCueTiming { start_ms, end_ms })
    .collect()
}

#[test]
fn finds_a_fixed_positive_or_negative_offset() {
    let reference = fixture();
    for shift in [2_300, -2_700, 54_600, 0] {
        let ext: Vec<_> = reference
            .iter()
            .map(|c| SubtitleCueTiming {
                start_ms: c.start_ms + 60_000 - shift,
                end_ms: c.end_ms + 60_000 - shift,
            })
            .collect();
        let ref_at_position: Vec<_> = reference
            .iter()
            .map(|c| SubtitleCueTiming {
                start_ms: c.start_ms + 60_000,
                end_ms: c.end_ms + 60_000,
            })
            .collect();
        assert_eq!(find_shift(&ext, &ref_at_position), Some(shift));
    }
}

#[test]
fn rejects_missing_repeated_and_low_overlap_cues() {
    let reference = fixture();
    assert_eq!(find_shift(&reference, &[]), None);
    assert_eq!(find_shift(&reference, &[reference[0]; 6]), None);
    let unrelated = (0..8)
        .map(|i| SubtitleCueTiming {
            start_ms: 8_000 + i * 9_900,
            end_ms: 8_200 + i * 9_900,
        })
        .collect::<Vec<_>>();
    assert_eq!(find_shift(&unrelated, &reference), None);
    let pattern = (0..24)
        .map(|i| SubtitleCueTiming {
            start_ms: 1_000 + i * 3_000,
            end_ms: 1_500 + i * 3_000,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        find_shift(&pattern, &pattern[6..18]),
        None,
        "several shifts score equally"
    );
}

#[test]
fn bounds_and_invalid_timestamps_fail_closed() {
    let reference = fixture();
    let mut invalid = reference.clone();
    invalid[0].end_ms = i64::MAX;
    assert_eq!(find_shift(&reference, &invalid), None);
    assert_eq!(
        find_shift(&vec![reference[0]; MAX_EXTERNAL_CUES + 1], &reference),
        None
    );
    assert_eq!(
        find_shift(&reference, &vec![reference[0]; MAX_REFERENCE_CUES + 1]),
        None
    );
}
