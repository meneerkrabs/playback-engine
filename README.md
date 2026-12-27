# Playback engine

Dependency-free playback decisions in Rust and TypeScript. The host owns media I/O,
player commands, timers and rendering. These modules neither play media nor verify
what a device actually decoded.

## Rust

Use a local Cargo path dependency on a pinned checkout, or copy `src/audio.rs`
and `src/subtitles.rs` as independent modules with `LICENSE`.

- `audio::Inventory`: call `start` with a fresh nonzero epoch, then `update` with
  lower-case language tags and unique player slot indices. A `Snapshot` resolves
  language, main and description preferences. In auto/original mode description
  prefers Dutch then English. Pass its stamp to `select` and acknowledge only
  accepted commands. `manual_choice` and `match_manual` match locale and role
  across rosters, not slot numbers. `TrackKey` also handles caption roles.
- `subtitles::find_shift(external, reference)` takes raw millisecond cues and returns
  an absolute offset (positive means display later). It searches ±60 seconds in
  100 ms steps. Missing, weak or ambiguous evidence returns `None`; no drift
  correction is attempted.

## TypeScript

Copy `web/*.ts` plus `LICENSE` from a pinned revision into your source tree.
No framework or install step is needed. Use a TypeScript bundler for browsers.

```ts
import { buildAudioLanguagePreferences, pickPreferredAudioLanguage } from "./web/audioPreferences.ts";
import { BufferWatch } from "./web/bufferPolicy.ts";

const preferred = buildAudioLanguagePreferences({ originalLanguage: "en" });
const tag = pickPreferredAudioLanguage(["fr", "en-GB"], preferred); // en-GB
const watch = new BufferWatch(1000, "frame:42");
const recover = watch.observe(6000, "frame:42"); // true, only once per episode
```

Use `isPlayable` after excluding errors and seeks. On each stalled tick call
`observe`, perform recovery if requested, then call `failover(nowMs, extended,
isPaused)` (20 s quiet, or 60 s extended). A changed nonempty progress key
restarts the quiet period. Discard the watch on clear. `automaticHandoffReason`
uses seconds, not milliseconds, and returns `upgrade`, `downshift` or `null`.

## Offline tests

With Rust 1.98.1 and Node 22.24.0 installed:

```sh
cargo +1.98.1 test --offline --locked
npm test
```

MIT; retain the included license when vendoring.
