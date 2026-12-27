import test from "node:test";
import assert from "node:assert/strict";
import * as audioPreferences from "../web/audioPreferences.ts";
import { automaticHandoffReason, isPlayable, BufferWatch } from "../web/bufferPolicy.ts";

test("original audio language wins over a manifest default dub", () => {
  const preferred = audioPreferences.buildAudioLanguagePreferences({
    originalLanguage: "en",
    deviceLanguages: ["nl-NL"],
  });

  assert.equal(
    audioPreferences.pickPreferredAudioLanguage(["yue", "nl", "en-US"], preferred),
    "en-US",
  );
});

test("audio preference matching accepts BCP-47 base-language equivalents", () => {
  assert.equal(
    audioPreferences.pickPreferredAudioLanguage(["yue-Hant", "en"], ["en-GB"]),
    "en",
  );
});
test("automatic handoff waits for a durable buffer and cooldown", () => {
  assert.equal(automaticHandoffReason({
    bufferSeconds: 29,
    stableSeconds: 90,
    cooldownSeconds: 90,
    rebuffered: false,
  }), null);
  assert.equal(automaticHandoffReason({
    bufferSeconds: 30,
    stableSeconds: 45,
    cooldownSeconds: 90,
    rebuffered: false,
  }), "upgrade");
  assert.equal(automaticHandoffReason({
    bufferSeconds: 90,
    stableSeconds: 90,
    cooldownSeconds: 20,
    rebuffered: false,
  }), null);
  assert.equal(automaticHandoffReason({
    bufferSeconds: 0,
    stableSeconds: 0,
    cooldownSeconds: 15,
    rebuffered: true,
  }), "downshift");
});

test("normalized exact match preserves original tag and ignores empty values", () => {
  assert.deepEqual(audioPreferences.buildAudioLanguagePreferences({originalLanguage: " en_US ", deviceLanguages: ["en-US", "NL", ""]}), ["en-us", "en", "nl"]);
  assert.equal(audioPreferences.pickPreferredAudioLanguage(["en", "EN_us"], ["en-US"]), "EN_us");
  assert.equal(audioPreferences.pickPreferredAudioLanguage(["", "fr"], ["de"]), "");
});

test("playability requires movement, readiness or evidence at current data", () => {
  const video = {currentTime: 0, paused: false, readyState: 2};
  assert.equal(isPlayable(video, 0, 0), false);
  assert.equal(isPlayable(video, 0, 1), true);
  assert.equal(isPlayable({...video, paused:true}, 0, 0), true);
  assert.equal(isPlayable({...video, readyState:3}, 0, 0), true);
  assert.equal(isPlayable({...video, readyState:1, currentTime:0.05}, 0, 0), false);
  assert.equal(isPlayable({...video, readyState:1, currentTime:0.051}, 0, 0), true);
});

test("progress resets quiet time but not the single recovery budget", () => {
  const watch = new BufferWatch(1000, "a");
  assert.equal(watch.observe(5999, "a"), false);
  assert.equal(watch.observe(6000, ""), true);
  assert.equal(watch.observe(21000, "b"), false);
  assert.equal(watch.failover(21000, false, () => false), false);
  assert.equal(watch.observe(41000, "b"), false);
  assert.equal(watch.failover(41000, false, () => true), false);
  assert.equal(watch.failover(41000, false, () => false), true);
  assert.equal(watch.failover(41001, false, () => false), false);
});

test("extended timeout does not check pause early", () => {
  const watch = new BufferWatch(1, "a");
  assert.equal(watch.failover(60000, true, () => assert.fail()), false);
  assert.equal(watch.failover(60001, true, () => false), true);
});
