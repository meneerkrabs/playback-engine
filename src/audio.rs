//! Selection over normalized, lower-case language tags and unique player slots.
//! Start each session with a fresh nonzero epoch. Only acknowledge commands
//! accepted by the player; selection does not imply audible playback.
use std::sync::Arc;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Track {
    pub index: i32,
    pub language: String,
    pub role: Option<Role>,
    pub track_id: Option<i32>,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Stamp {
    epoch: u32,
    revision: u64,
}

#[derive(Clone, Default)]
pub struct Snapshot {
    pub stamp: Stamp,
    tracks: Option<Arc<[Track]>>,
    /// Last commanded index acknowledged by the ABI, not inferred at start.
    pub selected: Option<i32>,
}

/// Explicit, finite, presentation metadata; never interpret label text or
/// a native trackId as evidence of a role. Unknown also blocks legacy matching.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Main,
    Dialogue,
    Description,
    Commentary,
    Dub,
    Subtitles,
    Sdh,
    Forced,
    Unknown,
}

impl Role {
    pub fn audio(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "main" => Self::Main,
            "dialogue" | "enhanced-dialogue" => Self::Dialogue,
            "description" | "audio-description" => Self::Description,
            "commentary" => Self::Commentary,
            "dub" => Self::Dub,
            _ => Self::Unknown,
        }
    }

    pub fn captions(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "subtitles" => Self::Subtitles,
            "captions" | "cc" | "sdh" => Self::Sdh,
            "forced" => Self::Forced,
            "commentary" => Self::Commentary,
            _ => Self::Unknown,
        }
    }
}

#[derive(Clone)]
pub struct TrackKey {
    language: String,
    role: Option<Role>,
}

impl TrackKey {
    pub fn new(language: &str, role: Option<Role>) -> Option<Self> {
        if role == Some(Role::Unknown) {
            return None;
        }
        Some(Self {
            language: exact_language(language)?,
            role,
        })
    }

    pub fn find<'a, I: Copy>(
        &self,
        tracks: impl Iterator<Item = (I, &'a str, Option<Role>)> + Clone,
    ) -> Option<I> {
        if self.role.is_none() && tracks.clone().any(|(_, _, role)| role.is_some()) {
            return None;
        }
        let mut matching = None;
        for (index, lang, role) in tracks {
            if exact_language(lang).as_deref() != Some(self.language.as_str()) {
                continue;
            }
            if role == Some(Role::Unknown) || (self.role.is_some() && role.is_none()) {
                return None;
            }
            if role == self.role && matching.replace(index).is_some() {
                return None;
            }
        }
        matching
    }
}

/// Last accepted manual command. Ambiguity is not an automatic preference.
#[derive(Clone)]
pub struct ManualChoice(Option<TrackKey>);

impl Snapshot {
    pub fn rows(&self) -> &[Track] {
        self.tracks.as_deref().unwrap_or(&[])
    }
    pub fn selectable(&self) -> bool {
        self.rows().len() > 1
    }

    /// The track to select for a saved preference, if one is unambiguous.
    /// `language` is `auto`, `original` or a primary code; `description`
    /// prefers an audio-description track when the roster declares one.
    pub fn preference(&self, language: &str, description: bool) -> Option<i32> {
        if !self.selectable() {
            return None;
        }
        let primary = |track: &&Track| {
            canonical_primary(track.language.split(['-', '_']).next().unwrap_or("")).to_owned()
        };
        if description {
            // Within the chosen language, else (auto/original) Dutch, then English.
            let described = |wanted: &str| {
                let mut found = self.rows().iter().filter(|track| {
                    track.role == Some(Role::Description) && primary(track) == wanted
                });
                let track = found.next()?;
                found.next().is_none().then_some(track.index)
            };
            let pick = match language {
                "auto" | "original" => described("nl").or_else(|| described("en")),
                code => described(code),
            };
            if let Some(index) = pick.filter(|&index| self.manual_choice(index).0.is_some()) {
                return Some(index);
            }
        }
        if language == "auto" {
            return None;
        }
        if language == "original" {
            // Only a declared main track is the original; without roles the
            // stream's own default stays.
            let mut mains = self
                .rows()
                .iter()
                .filter(|track| track.role == Some(Role::Main));
            let main = mains.next()?;
            return mains
                .next()
                .is_none()
                .then_some(main.index)
                .filter(|&index| self.manual_choice(index).0.is_some());
        }
        let mut candidates = self
            .rows()
            .iter()
            .filter(|track| primary(track) == language);
        if self.rows().iter().all(|track| track.role.is_none()) {
            return candidates.next().map(|track| track.index);
        }
        let preferred = candidates.find(|track| track.role == Some(Role::Main))?;
        self.manual_choice(preferred.index)
            .0
            .map(|_| preferred.index)
    }

    /// The single track in `language` when the roster declares no roles at
    /// all. A declared main track stays authoritative (see [`Self::preference`]),
    /// and an ambiguous roster is left to the stream's own default.
    pub fn original_language_track(&self, language: &str) -> Option<i32> {
        if !self.selectable() {
            return None;
        }
        let primary = canonical_primary(language.split(['-', '_']).next().unwrap_or(""));
        if primary.is_empty() || primary == "und" {
            return None;
        }
        if self.rows().iter().any(|track| track.role.is_some()) {
            return None;
        }
        let mut candidates = self.rows().iter().filter(|track| {
            canonical_primary(track.language.split(['-', '_']).next().unwrap_or("")) == primary
        });
        let track = candidates.next()?;
        candidates.next().is_none().then_some(track.index)
    }

    /// Resolve language and role in the acknowledged roster; indices are not portable.
    pub fn manual_choice(&self, index: i32) -> ManualChoice {
        let key = self
            .rows()
            .iter()
            .find(|track| track.index == index)
            .and_then(|track| TrackKey::new(&track.language, track.role))
            .filter(|key| self.match_key(key) == Some(index));
        ManualChoice(key)
    }

    pub fn match_manual(&self, choice: &ManualChoice) -> Option<i32> {
        self.match_key(choice.0.as_ref()?)
    }

    fn match_key(&self, key: &TrackKey) -> Option<i32> {
        key.find(
            self.rows()
                .iter()
                .map(|track| (track.index, track.language.as_str(), track.role)),
        )
    }
}

/// ISO 639-2 (B and T) and old ISO 639-1 codes of the preference languages,
/// mapped to the primary code the preferences store.
pub fn canonical_primary(tag: &str) -> &str {
    match tag {
        "nld" | "dut" => "nl",
        "eng" => "en",
        "spa" => "es",
        "deu" | "ger" => "de",
        "fra" | "fre" => "fr",
        "ita" => "it",
        "por" => "pt",
        "ara" => "ar",
        "ben" => "bn",
        "bul" => "bg",
        "cat" => "ca",
        "zho" | "chi" => "zh",
        "dan" => "da",
        "est" => "et",
        "fin" => "fi",
        "ell" | "gre" => "el",
        "heb" | "iw" => "he",
        "hin" => "hi",
        "hun" => "hu",
        "isl" | "ice" => "is",
        "ind" | "in" => "id",
        "jpn" => "ja",
        "kor" => "ko",
        "hrv" => "hr",
        "lav" => "lv",
        "lit" => "lt",
        "msa" | "may" => "ms",
        "nor" => "no",
        "nob" => "nb",
        "ukr" => "uk",
        "fas" | "per" => "fa",
        "pol" => "pl",
        "ron" | "rum" => "ro",
        "rus" => "ru",
        "srp" => "sr",
        "slv" => "sl",
        "slk" | "slo" => "sk",
        "tam" => "ta",
        "tel" => "te",
        "tha" => "th",
        "ces" | "cze" => "cs",
        "tur" => "tr",
        "urd" => "ur",
        "vie" => "vi",
        "swe" => "sv",
        other => other,
    }
}

pub fn exact_language(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.len() > 32
        || !raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return None;
    }
    let raw = raw.to_ascii_lowercase();
    let mut parts = raw.split(['-', '_']);
    let primary = parts.next()?;
    if !(2..=3).contains(&primary.len())
        || !primary.bytes().all(|b| b.is_ascii_lowercase())
        || matches!(primary, "und" | "mul" | "zxx" | "mis")
        || ("qaa"..="qtz").contains(&primary)
    {
        return None;
    }
    let mut tag = canonical_primary(primary).to_owned();
    // Inventory already lower-cases and validates the characters. Keep region
    // and other subtags; don't guess that en, en-US and en-GB are interchangeable.
    for part in parts {
        if part.is_empty() || part.len() > 8 {
            return None;
        }
        tag.push('-');
        tag.push_str(part);
    }
    Some(tag)
}

#[derive(Default)]
pub struct Inventory {
    snap: Snapshot,
}

impl Inventory {
    pub const fn new() -> Self {
        Self {
            snap: Snapshot {
                stamp: Stamp {
                    epoch: 0,
                    revision: 0,
                },
                tracks: None,
                selected: None,
            },
        }
    }

    pub fn start(&mut self, epoch: u32) {
        self.snap = Snapshot {
            stamp: Stamp { epoch, revision: 0 },
            ..Default::default()
        };
    }

    pub fn snapshot(&self, epoch: u32) -> Snapshot {
        if epoch == 0 || self.snap.stamp.epoch != epoch {
            Snapshot::default()
        } else {
            self.snap.clone()
        }
    }

    pub fn update(&mut self, epoch: u32, rows: Vec<Track>) {
        if epoch == 0 || self.snap.stamp.epoch != epoch {
            return;
        }
        if rows.as_slice() == self.snap.rows() {
            return;
        }
        self.snap.stamp.revision += 1;
        self.snap.tracks = Some(rows.into());
        self.snap.selected = None;
    }

    pub fn select(
        &mut self,
        epoch: u32,
        stamp: Stamp,
        index: i32,
        command: impl FnOnce(i32) -> bool,
    ) -> bool {
        if epoch == 0
            || stamp.epoch != epoch
            || self.snap.stamp != stamp
            || !self.snap.selectable()
            || !self.snap.rows().iter().any(|track| track.index == index)
        {
            return false;
        }
        if !command(index) {
            return false;
        }
        self.snap.selected = Some(index);
        true
    }
}
