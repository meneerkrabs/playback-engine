use playback_engine::audio::*;
fn roster(entries: &[(i32, &str, Option<&str>)]) -> Snapshot {
    let mut inventory = Inventory::new();
    inventory.start(1);
    inventory.update(
        1,
        entries
            .iter()
            .map(|&(index, language, role)| Track {
                index,
                language: language.to_ascii_lowercase(),
                role: role.map(Role::audio),
                track_id: None,
            })
            .collect(),
    );
    inventory.snapshot(1)
}
#[test]
fn original_audio_is_the_one_declared_main_track_and_needs_roles() {
    let roles = roster(&[
        (0, "nld", Some("dub")),
        (1, "jpn", Some("main")),
        (2, "eng", Some("dub")),
    ]);
    assert_eq!(roles.preference("original", false), Some(1));
    assert_eq!(
        roles.preference("ja", false),
        Some(1),
        "three-letter codes match the stored primary"
    );
    let plain = roster(&[(0, "nld", None), (1, "jpn", None)]);
    assert_eq!(
        plain.preference("original", false),
        None,
        "no roles: the stream default stays"
    );
    let two_mains = roster(&[(0, "nld", Some("main")), (1, "eng", Some("main"))]);
    assert_eq!(
        two_mains.preference("original", false),
        None,
        "ambiguous is not a choice"
    );
}

#[test]
fn original_language_track_needs_a_role_free_unambiguous_roster() {
    let plain = roster(&[(0, "nld", None), (1, "eng", None), (2, "nld", None)]);
    assert_eq!(
        plain.original_language_track("nl"),
        None,
        "two Dutch tracks are ambiguous"
    );
    let single = roster(&[(0, "nld", None), (1, "eng", None), (2, "deu", None)]);
    assert_eq!(single.original_language_track("nl"), Some(0));
    assert_eq!(
        single.original_language_track("nld"),
        Some(0),
        "three-letter codes match the primary"
    );
    let roles = roster(&[(0, "nld", Some("dub")), (1, "jpn", Some("main"))]);
    assert_eq!(
        roles.original_language_track("ja"),
        None,
        "a declared main stays authoritative"
    );
    assert_eq!(single.original_language_track("und"), None);
    assert_eq!(single.original_language_track(""), None);
}

#[test]
fn audio_description_is_preferred_only_when_declared_and_unambiguous() {
    let roster_ad = roster(&[
        (0, "nld", Some("main")),
        (1, "nld", Some("description")),
        (2, "eng", Some("description")),
    ]);
    assert_eq!(
        roster_ad.preference("auto", true),
        Some(1),
        "auto prefers Dutch description"
    );
    assert_eq!(roster_ad.preference("en", true), Some(2));
    assert_eq!(
        roster_ad.preference("nl", false),
        Some(0),
        "switched off: the main track"
    );
    let none = roster(&[(0, "nld", Some("main")), (1, "eng", Some("main"))]);
    assert_eq!(
        none.preference("nl", true),
        Some(0),
        "no description track: the language choice stands"
    );
    assert_eq!(none.preference("auto", true), None);
    let twice = roster(&[
        (0, "nld", Some("description")),
        (1, "nld", Some("description")),
        (2, "eng", None),
    ]);
    assert_eq!(
        twice.preference("auto", true),
        None,
        "two Dutch description tracks are ambiguous"
    );
}

#[test]
fn every_preference_language_maps_its_three_letter_codes() {
    for (three, two) in [
        ("deu", "de"),
        ("ger", "de"),
        ("fre", "fr"),
        ("zho", "zh"),
        ("ces", "cs"),
        ("nob", "nb"),
        ("nor", "no"),
        ("swe", "sv"),
        ("iw", "he"),
    ] {
        assert_eq!(canonical_primary(three), two);
    }
    let german = roster(&[(0, "ger", None), (1, "fra", None)]);
    assert_eq!(german.preference("de", false), Some(0));
    assert_eq!(german.preference("fr", false), Some(1));
}

#[test]
fn manual_audio_matches_the_complete_language_in_the_new_roster() {
    let old = roster(&[(0, "eng", None), (2, "dut_NL", None)]);
    let new = roster(&[(0, "nl-BE", None), (1, "nl-NL", None), (2, "eng", None)]);
    assert_eq!(new.match_manual(&old.manual_choice(2)), Some(1));
    let no_exact_locale = roster(&[(0, "nl", None), (1, "nld-BE", None)]);
    assert_eq!(no_exact_locale.match_manual(&old.manual_choice(2)), None);
}

#[test]
fn manual_audio_distinguishes_two_same_language_roles_and_no_mixed_fallback() {
    let old = roster(&[(0, "nl", Some("main")), (2, "nl", Some("description"))]);
    let new = roster(&[(0, "nld", Some("description")), (1, "nl", Some("main"))]);
    let duplicate = roster(&[
        (0, "nl", Some("description")),
        (1, "nl", Some("description")),
    ]);
    let partial = roster(&[(0, "nl", Some("description")), (1, "nl", None)]);
    let legacy = roster(&[(0, "nl", None), (1, "en", None)]);
    assert_eq!(new.match_manual(&old.manual_choice(2)), Some(0));
    assert_eq!(new.preference("nl", false), Some(1));
    assert_eq!(duplicate.match_manual(&old.manual_choice(2)), None);
    assert_eq!(partial.match_manual(&old.manual_choice(2)), None);
    assert_eq!(legacy.match_manual(&old.manual_choice(2)), None);
    assert_eq!(new.match_manual(&legacy.manual_choice(0)), None);
}

#[test]
fn manual_audio_rejects_ambiguous_and_unidentified_tracks() {
    let one = roster(&[(0, "nl", None), (1, "en", None)]);
    let ambiguous = roster(&[(0, "nld", None), (1, "dut", None), (2, "en", None)]);
    let unknown = roster(&[
        (0, "und", None),
        (1, "zxx", None),
        (2, "en--gb", None),
        (3, "nl", None),
    ]);
    assert_eq!(ambiguous.match_manual(&one.manual_choice(0)), None);
    assert_eq!(one.match_manual(&ambiguous.manual_choice(0)), None);
    for index in [0, 1, 2, 18] {
        assert_eq!(
            unknown.match_manual(&unknown.manual_choice(index)),
            None,
            "{index}"
        );
    }
}

#[test]
fn stale_and_failed_commands_leave_selection_unchanged() {
    let mut inv = Inventory::new();
    inv.start(1);
    let rows = roster(&[(0, "nl", None), (2, "en", None)]).rows().to_vec();
    inv.update(1, rows.clone());
    let stamp = inv.snapshot(1).stamp;
    assert!(!inv.select(1, stamp, 1, |_| panic!()));
    assert!(inv.select(1, stamp, 2, |i| i == 2));
    inv.update(1, rows.clone());
    assert!(!inv.select(1, stamp, 0, |_| false));
    assert_eq!(inv.snapshot(1).selected, Some(2));
    inv.update(1, vec![]);
    inv.update(1, rows.clone());
    assert!(!inv.select(1, stamp, 2, |_| panic!()));
    inv.start(2);
    inv.update(1, rows);
    assert!(inv.snapshot(2).rows().is_empty());
}
#[test]
fn caption_roles_are_not_interchangeable() {
    let key = TrackKey::new("en", Some(Role::captions("cc"))).unwrap();
    assert_eq!(
        key.find([(0, "en", Some(Role::Forced)), (1, "eng", Some(Role::Sdh))].into_iter()),
        Some(1)
    );
    assert!(TrackKey::new("en", Some(Role::captions("other"))).is_none());
}
