import assert from 'node:assert/strict';
import test from 'node:test';
import { estimateAccountQuotaPace, type AccountQuotaPoint } from './accountQuotaPace';

const hour = 3_600_000;
const point = (at: number, remaining: number, reset: number | null = 12, change: number | null = -10): AccountQuotaPoint => ({
  observedAt: at * hour, remaining, resetAt: reset === null ? null : reset * hour, change,
});
const falling = [point(1, 50), point(2, 40), point(3, 30)];

test('estimates percentage points per hour for the selected account and cycle', () => {
  const result = estimateAccountQuotaPace(falling, 4 * hour);
  assert.equal(result.status, 'depletion');
  if (result.status !== 'depletion') assert.fail();
  assert.equal(result.rate, 10);
  assert.equal(result.depletionAt, 6 * hour);
  assert.equal(result.samples, 3);
  assert.equal(result.from, hour);
  assert.equal(result.to, 3 * hour);
  assert.equal(estimateAccountQuotaPace(falling, 6 * hour).status, 'needsReading');
  assert.equal(estimateAccountQuotaPace(falling, 8 * hour).status, 'stale');
});

test('only projects within the known reset and fresh observation window', () => {
  const resetsFirst = falling.map(p => ({ ...p, resetAt: 5 * hour }));
  assert.equal(estimateAccountQuotaPace(resetsFirst, 4 * hour).status, 'resetFirst');
  assert.equal(estimateAccountQuotaPace(resetsFirst, 5 * hour).status, 'stale');
  assert.equal(estimateAccountQuotaPace([point(3, 50, null)], 3 * hour).status, 'unknownReset');
  assert.equal(estimateAccountQuotaPace([point(3, 0)], 3 * hour).status, 'empty');
  assert.equal(estimateAccountQuotaPace(falling, 2 * hour).status, 'insufficient');
});

test('requires enough consecutive readings after a refill, reset, or observation gap', () => {
  for (const end of [point(4, 80), point(4, 20, 14), point(4, 20, 12, null), point(8, 20)]) {
    assert.equal(estimateAccountQuotaPace([...falling, end], end.observedAt).status, 'insufficient');
  }
  assert.equal(estimateAccountQuotaPace([point(1, 50), point(1.1, 48), point(1.2, 44)], 2 * hour).status, 'insufficient');
  assert.equal(estimateAccountQuotaPace(falling.map(p => ({ ...p, remaining: 50 })), 4 * hour).status, 'flat');
});
