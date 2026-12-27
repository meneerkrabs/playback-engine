export const RECHECK_MS = 750;
const RECOVERY_MS = 5_000;
const FAILOVER_MS = 20_000;
const EXTENDED_FAILOVER_MS = 60_000;

export function automaticHandoffReason(sample: {
  bufferSeconds: number;
  stableSeconds: number;
  cooldownSeconds: number;
  rebuffered: boolean;
}): "upgrade" | "downshift" | null {
  if (sample.rebuffered) return sample.cooldownSeconds >= 15 ? "downshift" : null;
  if (sample.cooldownSeconds < 60) return null;
  if (sample.bufferSeconds >= 30 && sample.stableSeconds >= 45) return "upgrade";
  return null;
}

export function isPlayable(
  video: { currentTime: number; paused: boolean; readyState: number },
  startedAt: number,
  frames: number,
): boolean {
  const playheadMoved = video.currentTime > startedAt + 0.05;
  return playheadMoved || video.readyState >= 3 ||
    (video.readyState >= 2 && (frames > 0 || video.paused || video.currentTime > 0));
}

/** One watch per buffering episode. Supply all timestamps in milliseconds. */
export class BufferWatch {
  readonly startedWallMs: number;
  private lastProgressKey: string;
  private lastProgressWallMs: number;
  private recoveryTried = false;
  private failoverTriggered = false;

  constructor(now: number, key: string) {
    this.startedWallMs = this.lastProgressWallMs = now;
    this.lastProgressKey = key;
  }

  private quietElapsed(now: number): number {
    return now - Math.max(this.startedWallMs, this.lastProgressWallMs);
  }

  /** A true result requests a single recovery attempt. Empty keys are not progress. */
  observe(now: number, key: string): boolean {
    if (key && key !== this.lastProgressKey) {
      this.lastProgressKey = key;
      this.lastProgressWallMs = now;
    }
    if (this.recoveryTried || this.quietElapsed(now) < RECOVERY_MS) return false;
    this.recoveryTried = true;
    return true;
  }

  /** Call after observe and recovery. Pause defers rather than consumes failover. */
  failover(now: number, extended: boolean, isPaused: () => boolean): boolean {
    const delay = extended ? EXTENDED_FAILOVER_MS : FAILOVER_MS;
    if (this.failoverTriggered || this.quietElapsed(now) < delay || isPaused()) return false;
    this.failoverTriggered = true;
    return true;
  }
}
