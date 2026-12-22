import assert from 'node:assert/strict';
import test from 'node:test';
import type { WorkbuddyAccount } from '../types/workbuddy';
import { loadHookModule } from '../../tests/helpers/reactHookHarness';
import { isWorkbuddyAuthError, workbuddyNeedsReauthorization } from './workbuddyAuth';

test('WorkBuddy prompts only for an expired login or a verified revocation', () => {
  for (const status of ['expired', 'reauth_required', 'reauthorization_required']) {
    assert.equal(workbuddyNeedsReauthorization({ status } as WorkbuddyAccount), true);
  }
  for (const error of ['offline', 'BUDDY_RESOURCE_HTTP: get-user-resource-summary 401', 'gateway timeout']) {
    assert.equal(workbuddyNeedsReauthorization({ quota_query_last_error: error } as WorkbuddyAccount), false);
  }
  assert.ok(workbuddyNeedsReauthorization({ quota_query_last_error: 'WORKBUDDY_REAUTH_REQUIRED' } as WorkbuddyAccount));
});

test('a saved quota balance with an expired login cannot report a successful manual refresh', async (t) => {
  const result = { id: 'selected', status: 'active', quota_query_last_error: '', credits: 7 };
  const fixture = loadHookModule(new URL('../services/workbuddyService.ts', import.meta.url), {
    '@tauri-apps/api/core': {
      invoke: async (command: string, args: { accountId: string }) => {
        assert.equal(command, 'refresh_workbuddy_token');
        assert.equal(args.accountId, result.id);
        return result;
      },
    },
  });
  t.after(fixture.unmount);
  const refresh = () => fixture.exports.refreshWorkbuddyToken(result.id);
  assert.equal(await refresh(), result);
  result.quota_query_last_error = 'WORKBUDDY_REAUTH_REQUIRED';
  await assert.rejects(refresh(), isWorkbuddyAuthError);
  assert.equal(result.credits, 7);
  result.quota_query_last_error = '';
  result.status = 'expired';
  await assert.rejects(refresh(), isWorkbuddyAuthError);
  result.status = 'active';
  assert.equal(await refresh(), result);
});
