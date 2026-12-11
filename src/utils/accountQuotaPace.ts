export interface AccountQuotaPoint {
  observedAt: number;
  remaining: number;
  resetAt: number | null;
  change: number | null;
}

const HOUR = 3_600_000;
const FRESH_FOR = 5 * HOUR;

/** Input is a single account generation and model, in observation order. */
export function estimateAccountQuotaPace(points: readonly AccountQuotaPoint[], now: number) {
  const last = points[points.length - 1];
  if (!last || last.observedAt > now) return { status: 'insufficient' } as const;
  const expiresAt = Math.min(last.observedAt + FRESH_FOR, last.resetAt ?? Infinity);
  if (now >= expiresAt) return { status: 'stale' } as const;
  if (last.resetAt === null) return { status: 'unknownReset', expiresAt } as const;
  if (last.remaining === 0) return { status: 'empty', expiresAt } as const;

  // A changed reset, refill or long gap starts a new observation interval.
  let start = points.length - 1;
  while (start > 0) {
    const next = points[start];
    const prev = points[start - 1];
    const interval = next.observedAt - prev.observedAt;
    if (prev.resetAt !== last.resetAt || next.change === null || next.remaining > prev.remaining
      || interval <= 0 || interval >= FRESH_FOR) break;
    start--;
  }
  const samples = points.length - start;
  const first = points[start];
  const span = last.observedAt - first.observedAt;
  if (samples < 3 || span < HOUR / 2) return { status: 'insufficient', expiresAt } as const;
  const coverage = { samples, from: first.observedAt, to: last.observedAt, expiresAt };
  const rate = (first.remaining - last.remaining) * HOUR / span;
  if (rate === 0) return { status: 'flat', ...coverage } as const;
  const depletionAt = last.observedAt + last.remaining * HOUR / rate;
  if (depletionAt >= last.resetAt) return { status: 'resetFirst', rate, ...coverage } as const;
  if (depletionAt <= now) return { status: 'needsReading', rate, ...coverage } as const;
  return { status: 'depletion', rate, depletionAt, ...coverage } as const;
}
