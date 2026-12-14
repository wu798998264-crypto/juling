import assert from 'node:assert/strict';
import test from 'node:test';
import type { Account } from '../types/account';
import { createAntigravityAccountComparator } from './antigravityAccountSort';

test('switch-time order uses successful switches and places unknown times last', () => {
  const accounts = [
    { id: 'unknown', created_at: 1, last_used: 300 },
    { id: 'latest', created_at: 2, last_used: 200, last_switched_at: 30 },
    { id: 'oldest', created_at: 3, last_used: 100, last_switched_at: 10 },
  ] as Account[];
  const options = {
    displayGroups: [],
    currentAccountId: 'latest',
  };
  const order = (sortBy: string, sortDirection: 'asc' | 'desc') =>
    accounts.slice().sort(createAntigravityAccountComparator({
      ...options,
      sortBy,
      sortDirection,
    })).map((account) => account.id);

  assert.deepEqual(order('last_switched_at', 'asc'), ['oldest', 'latest', 'unknown']);
  assert.deepEqual(order('last_switched_at', 'desc'), ['latest', 'oldest', 'unknown']);
  assert.deepEqual(order('created_at', 'asc'), ['latest', 'unknown', 'oldest']);
});

test('quota sorting reads each account once per sort, including group ties', () => {
  const reads = new Map<string, number>();
  const accounts = [40, 90, 10, 60].map((other) => ({
    id: String(other),
    get quota() {
      const id = String(other);
      reads.set(id, (reads.get(id) ?? 0) + 1);
      return { last_updated: 0, models: [
        { name: 'claude', percentage: 50, reset_time: '' },
        { name: 'gemini', percentage: other, reset_time: '' },
      ] };
    },
  })) as Account[];
  for (const sortBy of ['overall', 'group']) {
    reads.clear();
    const sorted = accounts.slice().sort(createAntigravityAccountComparator({
      sortBy, sortDirection: 'desc',
      displayGroups: [{ id: 'group', name: 'Claude', models: ['claude'] }],
    }));
    assert.deepEqual(sorted.map(({ id }) => id), ['90', '60', '40', '10']);
    assert.deepEqual(accounts.map(({ id }) => reads.get(id)), [1, 1, 1, 1]);
  }
});

test('the same account objects are ranked afresh after a local quota reset', (t) => {
  const now = Date.UTC(2026, 0, 1);
  t.mock.timers.enable({ apis: ['Date'], now });
  const accounts = [10, 80].map((percentage, i) => ({
    id: String(i),
    quota: { last_updated: 0, models: [{
      name: 'gemini-5h', percentage, reset_time: new Date(now + (i + 1) * 1000).toISOString(),
    }] },
  })) as Account[];
  const sorted = () => accounts.slice().sort(createAntigravityAccountComparator({
    sortBy: 'overall', sortDirection: 'desc', displayGroups: [],
  })).map(({ id }) => id);
  assert.deepEqual(sorted(), ['1', '0']);
  t.mock.timers.tick(1000);
  assert.deepEqual(sorted(), ['0', '1']);
});

test('expired five-hour buckets cannot move accounts above an active weekly cap or stale snapshots', () => {
  const expired = new Date(Date.now() - 60000).toISOString();
  const future = new Date(Date.now() + 60000).toISOString();
  const model = { name: 'gemini-5h', percentage: 0, reset_time: expired };
  const quota = { last_updated: 0, models: [model] };
  const accounts = [
    { id: 'limited', quota: { ...quota, quota_summary_groups: [{
      id: 'gemini', name: 'Gemini', windows: [
        { id: 'gemini:weekly', period: 'weekly', percentage: 0, reset_time: future },
      ],
    }] } },
    { id: 'disabled', disabled: true, quota },
    { id: 'stale', quota: { ...quota, quota_summary_stale: true } },
    { id: 'forbidden', quota: { ...quota, is_forbidden: true } },
    { id: 'unknown', quota: { ...quota, models: [{ ...model, reset_time: 'unknown' }] } },
    { id: 'available', quota: { ...quota, models: [{ ...model, reset_time: future, percentage: 75 }] } },
    { id: 'restored', quota },
  ] as Account[];
  accounts.sort(createAntigravityAccountComparator({
    sortBy: 'overall', sortDirection: 'desc', displayGroups: [],
  }));
  assert.deepEqual(accounts.slice(0, 2).map(({ id }) => id), ['restored', 'available']);
  assert.equal(model.percentage, 0);
});
