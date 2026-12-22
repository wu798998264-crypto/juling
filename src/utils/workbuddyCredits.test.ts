import assert from 'node:assert/strict';
import test from 'node:test';
import { PACKAGE_CODE as code, type WorkbuddyAccount } from '../types/codebuddy-suite.ts';
import { getWorkbuddyAiCredits, getWorkbuddyAiDailyResetAt, getWorkbuddyAiPlan, getWorkbuddyCredits, getWorkbuddyExpiringCredits, readWorkbuddyCreditPackage, workbuddyCreditPercent } from './workbuddyCredits.ts';

const now = Date.parse('2026-11-05T12:00:00+08:00');
const active = (PackageCode: string, total: number, left: number, DeductionEndTime = now + 3600000) => ({
  PackageCode, Status: 0, DeductionEndTime,
  CycleCapacitySizePrecise: String(total), CycleCapacityRemainPrecise: String(left),
});
const account = (resources: object[], resourceSummary?: object) => ({
  usage_raw: { data: { resources, resourceSummary } },
}) as WorkbuddyAccount;

test('WorkBuddy uses official summary and separates plan credits and rewards', () => {
  const credits = getWorkbuddyCredits(account([
    active(code.proMon, 500, 400), active(code.freeMon, 500, 500),
    active(code.activity, 100, 70), active(code.bonus30, 100, 100, now - 1),
    active(code.bonus28, 200, 180), active(code.extra, 50, 45),
  ], { Packages: [{ CycleRemainCapacity: '695.5' }] }), now);
  assert.equal(credits.left, 695.5);
  assert.deepEqual(credits.groups.map(({ kind, left, used }) => [kind, left, used]), [
    ['planBase', 400, 100], ['planBonus', 180, 20], ['benefit', 70, 30], ['addon', 45, 5],
  ]);
  assert.equal(credits.groups[2].expiring, true);
});

test('WorkBuddy preserves cached resource data and distinguishes missing quota from zero', () => {
  const resource = active(code.freeMon, 500, 500);
  const cached = {
    quota_raw: { userResource: { Response: { Data: { Accounts: [resource] } } } },
  } as WorkbuddyAccount;
  assert.equal(getWorkbuddyCredits(cached, now).left, 500);
  assert.equal(getWorkbuddyCredits(account([], { Packages: [] }), now).left, 0);
  assert.equal(getWorkbuddyCredits(account([]), now).left, null);
});

test('WorkBuddy grant details use lifetime capacity before cycle capacity', () => {
  const details = readWorkbuddyCreditPackage({
    ResourceId: 123,
    PackageName: 'Buddy 加油站签到',
    CapacitySizePrecise: '100',
    CapacityUsedPrecise: '12.5',
    CycleCapacitySizePrecise: '50',
    CycleCapacityRemainPrecise: '10',
    ExpiredTime: now,
  });
  assert.deepEqual(details, {
    id: '123', name: 'Buddy 加油站签到', total: 100, used: 12.5, left: 87.5, expireAt: now,
  });
});

test('WorkBuddy expired grants show actual consumed credits and the official grant reason', () => {
  const details = readWorkbuddyCreditPackage({
    PackageName: '平台奖励积分',
    AccountAttributes: [{ Key: 'grantReason', Value: 'Buddy 加油站签到' }],
    CapacitySizePrecise: '100',
    CapacityUsedPrecise: '100',
    ActualCycleCapacityUsed: '0',
  }, true);
  assert.equal(details.name, 'Buddy 加油站签到');
  assert.equal(details.used, 0);
  assert.equal(details.left, 100);
});

test('WorkBuddy AI uses the Codex FREE badge for the official free plan', () => {
  const cycleEnd = now + 3600000;
  const free = account([
    { ...active(code.freeMonIntl, 100, 98.06), CycleEndTime: new Date(cycleEnd).toISOString() },
  ], { SubscriptionPackageCode: code.freeMonIntl, SubscriptionPackageName: 'Free', Packages: [{ CycleRemainCapacity: '98.06' }] });
  const credits = getWorkbuddyAiCredits(free, now);
  assert.deepEqual(getWorkbuddyAiPlan(free), { label: 'FREE', style: 'free' });
  assert.equal(credits.left, 98.06);
  const [base] = credits.groups;
  assert.equal(base.kind, 'planBase');
  assert.equal(base.time, cycleEnd + 1000);
  assert.equal(base.used.toFixed(2), '1.94');
  assert.equal(workbuddyCreditPercent(base.total, base.left, Math.floor), 98);
  assert.equal(workbuddyCreditPercent(base.total, base.used, Math.round), 2);
});

test('WorkBuddy AI keeps the gray FREE badge when only the billing name or cached label is available', () => {
  const billing = account([], { SubscriptionPackageName: 'Free', SubscriptionPackageCode: 'new-free-code' });
  const display = { label: 'FREE', style: 'free' };
  assert.deepEqual(getWorkbuddyAiPlan(billing), display);
  assert.deepEqual(getWorkbuddyAiPlan({ ...account([]), plan_type: display.label }), display);
  assert.equal(getWorkbuddyAiPlan(account([], { SubscriptionPackageName: 'New Plan', IsPaidUser: true })).style, 'unknown');
});

test('WorkBuddy AI uses the billing subscription name and counts older free grants as rewards', () => {
  const paid = account([
    active(code.proMon, 500, 300),
    active(code.freeMon, 100, 75),
    active(code.gift, 10, 5),
  ], { SubscriptionPackageCode: code.proMon, SubscriptionPackageName: 'Pro Monthly', Packages: [
    { CycleRemainCapacity: '300' }, { CycleRemainCapacity: '80' },
  ] });
  assert.deepEqual(getWorkbuddyAiPlan(paid), { label: 'Pro Monthly', style: 'pro' });
  assert.deepEqual(getWorkbuddyAiCredits(paid, now).groups.map(({ kind, left }) => [kind, left]), [
    ['planBase', 300], ['benefit', 80],
  ]);
  assert.equal(getWorkbuddyAiPlan(account([])).label, 'UNKNOWN');
});

test('WorkBuddy AI keeps the usage row for a fully unused plan without package details', () => {
  const summary = {
    SubscriptionPackageCode: code.freeMonIntl,
    Packages: [{ PackageCode: code.freeMonIntl, CycleTotalCapacity: '100', CycleRemainCapacity: '100', CycleUsedCapacity: '0' }],
  };
  const [base] = getWorkbuddyAiCredits(account([], summary), now).groups;
  assert.equal(base.kind, 'planBase');
  assert.equal(base.used, 0);
  assert.equal(base.total, 100);
  assert.equal(workbuddyCreditPercent(base.total, base.left, Math.floor), 100);
  assert.equal(getWorkbuddyAiCredits(account([], { Packages: [] }), now).groups.length, 0);
});

test('WorkBuddy expiring badge only counts reward and addon packages inside the horizon', () => {
  const expiring = getWorkbuddyExpiringCredits(account([
    active(code.proMon, 500, 400, now + 3600000),
    active(code.activity, 100, 70, now + 3 * 3600000),
    active(code.extra, 50, 45, now + 20 * 3600000),
    active(code.bonus30, 100, 100, now - 1),
    active(code.bonus29, 80, 0, now + 3600000),
    active(code.bonus28, 200, 180, now + 40 * 3600000),
  ]), now);
  assert.deepEqual(expiring.packages.map(({ group, left }) => [group, left]), [
    ['benefit', 70], ['addon', 45],
  ]);
  assert.equal(expiring.total, 115);
});

test('WorkBuddy expiring badge sorts by expiry, keeps the horizon edge and prefers the grant reason', () => {
  const expiring = getWorkbuddyExpiringCredits(account([
    { ...active(code.extra, 20, 20, now + 5 * 3600000), AccountAttributes: [{ Key: 'grantReason', Value: 'Buddy 加油站签到' }] },
    active(code.activity, 10, 10, now + 3600000),
    active(code.bonus29, 10, 10, now + 24 * 3600000),
    active(code.activity, 10, 10, now + 24 * 3600000 + 1),
  ]), now);
  assert.deepEqual(expiring.packages.map(({ packageCode, name, expireAt }) => [packageCode, name, expireAt - now]), [
    [code.activity, '', 3600000],
    [code.extra, 'Buddy 加油站签到', 5 * 3600000],
    [code.bonus29, '', 24 * 3600000],
  ]);
  assert.equal(expiring.total, 40);
});

test('WorkBuddy AI treats free grants as expiring rewards', () => {
  const ai = getWorkbuddyExpiringCredits(account([
    active(code.freeMon, 100, 75, now + 3600000),
    active(code.gift, 10, 5, now + 7200000),
    active(code.proMon, 500, 300, now + 3600000),
  ]), now, 86400000, true);
  assert.deepEqual(ai.packages.map(({ group, left }) => [group, left]), [['benefit', 75], ['benefit', 5]]);
  assert.equal(ai.total, 80);
  assert.equal(getWorkbuddyExpiringCredits(account([active(code.freeMon, 100, 75, now + 3600000)]), now).packages.length, 0);
});

test('WorkBuddy expiring badge schedules the next wake-up outside the horizon', () => {
  const later = getWorkbuddyExpiringCredits(account([
    active(code.activity, 100, 70, now + 30 * 3600000),
    active(code.extra, 20, 20, now + 40 * 3600000),
    active(code.proMon, 500, 400, now + 3600000),
  ]), now);
  assert.equal(later.packages.length, 0);
  assert.equal(later.nextExpiryAt, now + 30 * 3600000);
  assert.equal(getWorkbuddyExpiringCredits(account([active(code.activity, 100, 70, now - 1)]), now).nextExpiryAt, null);
  assert.equal(getWorkbuddyExpiringCredits(account([active(code.bonus29, 10, 0, now + 3600000)]), now).nextExpiryAt, null);
});

const vip = 'TCACA_code_043_6oIkxT7Z0S';
const base = { PackageCode: vip, Status: 0, CycleCapacitySizePrecise: '3000', CycleCapacityRemainPrecise: '222' };
const addon = { PackageCode: code.extra38, Status: 0, CycleCapacitySizePrecise: 100, CycleCapacityRemainPrecise: 44 };

function dailyAccount(packages: unknown[] | undefined, resources: unknown[]): WorkbuddyAccount {
  return {
    id: 'wb', email: 'wb@example.test', access_token: 'fixture', created_at: 1, last_used: 1,
    quota_raw: { userResource: { data: {
      resourceSummary: { SubscriptionPackageCode: vip, Packages: packages }, resources,
    } } },
  };
}

test('WorkBuddy uses the selected base and active add-ons when a summary is empty or incomplete', () => {
  for (const packages of [undefined, [], [{ PackageCode: vip }], [
    { PackageCode: vip, CycleRemainCapacity: '10' }, { PackageCode: code.extra38, CycleRemainCapacity: '' },
  ]]) {
    const fixture = dailyAccount(packages, [
      { ...base, PackageCode: code.proMon }, base, addon, { ...addon, Status: 2 },
    ]);
    for (const read of [getWorkbuddyCredits, getWorkbuddyAiCredits]) {
      const credits = read(fixture);
      assert.equal(credits.left, 266);
      assert.deepEqual(credits.groups.map(group => group.left), [222, 44]);
    }
  }
});

test('WorkBuddy trusts complete summaries including explicit zero without adding the same details', () => {
  for (const amount of [0, '0', '11.25']) {
    const packages = [{ PackageCode: vip, CycleRemainCapacity: amount }];
    assert.equal(getWorkbuddyCredits(dailyAccount(packages, [base])).left, Number(amount));
  }
  assert.equal(getWorkbuddyCredits(dailyAccount([{ CycleRemainCapacity: '222' }, { CycleRemainCapacity: 44 }], [])).left, 266);
});

test('WorkBuddy does not report zero or a partial balance when both sources are incomplete', () => {
  for (const packages of [[], [{ PackageCode: vip }], [
    { PackageCode: vip, CycleTotalCapacity: 3000, CycleRemainCapacity: 222 }, { PackageCode: code.extra38 },
  ]]) {
    assert.equal(getWorkbuddyCredits(dailyAccount(packages, [])).left, null);
    assert.equal(getWorkbuddyAiCredits(dailyAccount(packages, [])).left, null);
  }
});

test('WorkBuddy AI shows the actual daily period without using a monthly reset or gift expiry', () => {
  const now = Date.parse('2026-12-22T13:32:00Z');
  const reset = Date.parse('2026-12-22T16:00:00Z');
  const end = '2026-12-22T23:59:59+08:00';
  const monthly = { ...base, CycleEndTime: '2026-12-31T23:59:59Z' };
  const gift = { ...addon, DeductionEndTime: end };
  const daily = { ...base, PackageCode: code.free, CycleEndTime: end };
  const slice = { ...monthly, CapacityType: 4, SlicePeriodUsageDetails: [{
    SlicePeriodEndTime: end, SlicePeriodCapacityRemainPrecise: '42', SlicePeriodCapacitySizePrecise: '50',
  }] };
  assert.equal(getWorkbuddyAiDailyResetAt(dailyAccount([], [monthly, gift]), now), null);
  assert.equal(getWorkbuddyAiDailyResetAt(dailyAccount([], [monthly, daily]), now), reset);
  assert.equal(getWorkbuddyAiDailyResetAt(dailyAccount([], [slice]), now), reset);
  assert.equal(getWorkbuddyAiDailyResetAt(dailyAccount([], [daily]), reset), null);
  assert.equal(getWorkbuddyAiDailyResetAt(dailyAccount([], [{ ...daily, Status: 2 }]), now), null);
  assert.equal(getWorkbuddyAiDailyResetAt(dailyAccount([{ ...daily, CycleResetTime: reset + 5000 }], []), now), reset + 5000);
  assert.equal(getWorkbuddyAiDailyResetAt(dailyAccount([], [{ ...daily, CycleEndTime: 'unknown' }]), now), null);
});

test('a summary-only WorkBuddy AI subscription uses its reported refresh, without assuming a daily cycle', () => {
  const reset = Date.parse('2026-12-31T16:00:00Z');
  const summary = { PackageCode: vip, CycleTotalCapacity: 500, CycleRemainCapacity: 0, CycleResetTime: reset };
  const item = dailyAccount([summary], []);
  assert.equal(getWorkbuddyAiCredits(item).groups[0].time, reset);
  assert.equal(getWorkbuddyAiDailyResetAt(item), null);
});
