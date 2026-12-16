import assert from 'node:assert/strict';
import test from 'node:test';
import type { Account } from '../types/account';
import { accountMatchesTypeFilters, accountVerificationReason, buildAccountTierCounts } from './accountFilters';

test('explicit service denial stays visible with a successful quota fallback', () => {
  const account = {id:'example', quota_error:{code:403,message:'service disabled',reason:'TOS_VIOLATION',timestamp:1}} as Account;
  assert.equal(accountVerificationReason(account, {}), 'tos_violation');
  assert.ok(accountMatchesTypeFilters(account, new Set(['TOS_VIOLATION']), {}));
  assert.equal(buildAccountTierCounts([account], {}).TOS_VIOLATION, 1);
  account.quota_error = {code:403, message:'Permission denied', timestamp:1};
  assert.equal(accountVerificationReason(account, {}), undefined);
  account.quota_error.reason = 'TOS_VIOLATION';
  assert.equal(accountVerificationReason(account, {}), 'tos_violation');
});
