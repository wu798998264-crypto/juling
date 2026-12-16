import assert from 'node:assert/strict';
import test from 'node:test';
import { saveCurrentAccountRefreshMinutesMap, sanitizeCurrentAccountRefreshMinutes } from './currentAccountRefresh.ts';

test('WorkBuddy accepts daily and weekly refresh schedules without changing other platforms', () => {
  assert.equal(sanitizeCurrentAccountRefreshMinutes(1440, 'workbuddy'), 1440);
  assert.equal(sanitizeCurrentAccountRefreshMinutes(10080, 'workbuddy'), 10080);
  assert.equal(sanitizeCurrentAccountRefreshMinutes(10081, 'workbuddy'), 10080);
  assert.equal(sanitizeCurrentAccountRefreshMinutes(1440, 'codex'), 999);
});

test('normalizing saved preferences preserves WorkBuddy weekly refresh and caps other platforms', () => {
  const stored = saveCurrentAccountRefreshMinutesMap({ workbuddy: 10080, codex: 1440 });
  assert.equal(stored.workbuddy, 10080);
  assert.equal(stored.codex, 999);
  assert.equal(stored.claude, 1);
});

test('WorkBuddy handles invalid and fractional inputs without skipping the one minute minimum', () => {
  assert.equal(sanitizeCurrentAccountRefreshMinutes(Number.NaN, 'workbuddy'), 1);
  assert.equal(sanitizeCurrentAccountRefreshMinutes(-1, 'workbuddy'), 1);
  assert.equal(sanitizeCurrentAccountRefreshMinutes(1440.9, 'workbuddy'), 1440);
});
