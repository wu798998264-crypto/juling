import test from 'node:test';
import assert from 'node:assert/strict';
import type { Account } from '../types/account';
import { isAntigravityQuotaUnsupported } from './account';

test('quota display uses explicit plan limitations without hiding real data or access denials', () => {
  const account = (quota: object, reason?: string) => ({ quota, quota_error: { reason } }) as Account;
  assert.equal(isAntigravityQuotaUnsupported(account({ quota_unsupported: true })), true);
  assert.equal(isAntigravityQuotaUnsupported(account({}, 'ANTIGRAVITY_QUOTA_UNSUPPORTED')), true);
  assert.equal(isAntigravityQuotaUnsupported(account({ subscription_tier: 'enterprise' })), false);
  assert.equal(isAntigravityQuotaUnsupported(account({ quota_unsupported: true, is_forbidden: true })), false);
  assert.equal(isAntigravityQuotaUnsupported(account({ quota_unsupported: true, models: [{ percentage: 0 }] })), false);
  assert.equal(isAntigravityQuotaUnsupported(null), false);
});
