import assert from 'node:assert/strict';
import { test } from 'node:test';
import { deferred, loadHookModule } from '../../tests/helpers/reactHookHarness';
import { normalizeAntigravityUsageRange } from './antigravityTokenUsageService';
import type { DashboardQueryRequest } from '../types/antigravityTokenUsage';
import { isMainWindowNavigablePage } from '../types/navigation';
import { resolvePlatformIdFromPage } from '../utils/accountSyncEvents';

test('normalizeAntigravityUsageRange preserves valid presets and falls back to 30d', () => {
  assert.equal(normalizeAntigravityUsageRange('today'), 'today');
  assert.equal(normalizeAntigravityUsageRange('7d'), '7d');
  assert.equal(normalizeAntigravityUsageRange('30d'), '30d');
  assert.equal(normalizeAntigravityUsageRange('month'), 'month');
  assert.equal(normalizeAntigravityUsageRange('all'), 'all');
  assert.equal(normalizeAntigravityUsageRange('invalid'), '30d');
  assert.equal(normalizeAntigravityUsageRange(null), '30d');
  assert.equal(normalizeAntigravityUsageRange(undefined), '30d');
});

test('antigravity-usage is navigable and preserves floating card platform target', () => {
  assert.equal(isMainWindowNavigablePage('antigravity-usage'), true);
  assert.equal(resolvePlatformIdFromPage('antigravity-usage'), null);
});

test('local usage queries let Rust choose the time zone and do not reuse fixed-offset results', async () => {
  const localResult = { source: 'local' };
  const fixedResult = { source: 'fixed' };
  const { exports: service } = loadHookModule(new URL('./antigravityTokenUsageService.ts', import.meta.url), {
    '@tauri-apps/api/core': {
      invoke: async (_command: string, { query }: { query: DashboardQueryRequest }) => {
        if ('tzOffsetMinutes' in query) {
          assert.equal(query.tzOffsetMinutes, 0);
          return fixedResult;
        }
        return localResult;
      },
    },
  });
  const local = { preset: 'today' };
  const fixed = { ...local, tzOffsetMinutes: 0 };
  assert.equal(await service.queryAntigravityTokenUsage(fixed), fixedResult);
  assert.equal(service.peekCachedAntigravitySummaryByPreset('today'), null);
  assert.equal(await service.queryAntigravityTokenUsage(local), localResult);
  assert.equal(service.peekCachedAntigravityTokenUsage(local), localResult);
  assert.equal(service.peekCachedAntigravityTokenUsage(fixed), fixedResult);
  assert.equal(service.peekCachedAntigravitySummaryByPreset('today'), localResult);
});

test('changing the local zone during a query refreshes the result and midnight expires both caches', async () => {
  let zone = 'America/New_York';
  let now = Date.parse('2026-12-07T12:00:00Z');
  class CalendarDate extends Date {
    constructor(value = now) { super(value); }
  }
  const before = deferred<{ zone: string }>();
  const after = { zone: 'America/Lima' };
  let calls = 0;
  const { exports: service } = loadHookModule(new URL('./antigravityTokenUsageService.ts', import.meta.url), {
    '@tauri-apps/api/core': { invoke: () => ++calls === 1 ? before.promise : Promise.resolve(after) },
  }, {
    Date: CalendarDate,
    Intl: { DateTimeFormat: () => ({ resolvedOptions: () => ({ timeZone: zone }) }) },
  });
  const query = { preset: 'today' };
  const loading = service.queryAntigravityTokenUsage(query);
  zone = after.zone;
  before.resolve({ zone: 'America/New_York' });
  assert.equal(await loading, after);
  assert.equal(calls, 2);
  assert.equal(service.peekCachedAntigravityTokenUsage(query), after);
  assert.equal(service.peekCachedAntigravitySummaryByPreset('today'), after);
  now += 86_400_000;
  assert.equal(service.peekCachedAntigravityTokenUsage(query), null);
  assert.equal(service.peekCachedAntigravitySummaryByPreset('today'), null);
});
