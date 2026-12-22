import assert from 'node:assert/strict';
import test from 'node:test';
import type { TFunction } from 'i18next';
import { AntigravityPostSwitchLaunchError, formatAntigravitySwitchError } from './antigravitySwitchError.ts';

test('desktop switch errors use localized keys while path recovery remains intact', () => {
  const t = ((key: string, options?: { error: string }) => `localized:${key}${options ? ':' + options.error : ''}`) as TFunction;
  assert.equal(formatAntigravitySwitchError(t, new Error('ANTIGRAVITY_SWITCH_BUSY')), 'localized:messages.antigravitySwitchBusy');
  assert.equal(formatAntigravitySwitchError(t, 'ANTIGRAVITY_SWITCH_PREPARATION_TIMEOUT'), 'localized:messages.antigravitySwitchPrepareTimeout');
  assert.equal(formatAntigravitySwitchError(t, 'APP_PATH_NOT_FOUND:antigravity'), 'APP_PATH_NOT_FOUND:antigravity');
  assert.equal(formatAntigravitySwitchError(t, 'provider failed'), 'provider failed');
  assert.equal(formatAntigravitySwitchError(t, 'ANTIGRAVITY_WINDOWS_CREDENTIAL_STORE_CAPACITY'), 'localized:messages.antigravityWindowsCredentialStoreCapacity');
  assert.equal(formatAntigravitySwitchError(t, new Error('ANTIGRAVITY_WINDOWS_CREDENTIAL_TOO_LARGE')), 'localized:messages.antigravityWindowsCredentialTooLarge');
  assert.equal(formatAntigravitySwitchError(t, 'ANTIGRAVITY_SWITCH_STATE_SAVE_FAILED: disk full'), 'localized:messages.antigravitySwitchStateSaveFailed:disk full');
  assert.equal(formatAntigravitySwitchError(t, 'ANTIGRAVITY_CLI_NOT_FOUND'), 'localized:antigravityLaunch.cliMissing');
  assert.equal(formatAntigravitySwitchError(t, 'ANTIGRAVITY_CLI_SWITCHED_TERMINAL_FAILED: permission denied'), 'localized:antigravityLaunch.switchedTerminalFailed:permission denied');
  assert.equal(formatAntigravitySwitchError(t, 'ANTIGRAVITY_T3CODE_NOT_FOUND'), 'localized:antigravityLaunch.t3CodeNotFound');
  assert.equal(formatAntigravitySwitchError(t, 'ANTIGRAVITY_UNIFIED_CLI_REQUIRED'), 'localized:accounts.oauth.unifiedCliRequired');
  assert.equal(formatAntigravitySwitchError(t, 'ANTIGRAVITY_UNIFIED_CLI_OUTDATED'), 'localized:accounts.oauth.unifiedCliOutdated');
  assert.equal(formatAntigravitySwitchError(t, 'ANTIGRAVITY_OAUTH_GOOGLE_ERROR:admin_policy_enforced'), 'localized:accounts.oauth.googleCallbackError:admin_policy_enforced');
  assert.equal(formatAntigravitySwitchError(t, 'ANTIGRAVITY_OAUTH_TIMEOUT'), 'localized:common.shared.oauth.sessionTimeout');
  assert.equal(formatAntigravitySwitchError(t, 'ANTIGRAVITY_OAUTH_NETWORK'), 'localized:common.shared.oauth.exchangeNetwork');
  assert.equal(formatAntigravitySwitchError(t, 'ANTIGRAVITY_OAUTH_EMPTY_CODE'), 'localized:common.shared.oauth.emptyCode');
  const restartNotice = 'Account switched. Close and reopen the Antigravity desktop app to apply the change.';
  assert.equal(formatAntigravitySwitchError(t, new AntigravityPostSwitchLaunchError(restartNotice)), restartNotice);
});
