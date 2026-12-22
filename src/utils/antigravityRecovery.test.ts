import assert from 'node:assert/strict';
import test from 'node:test';
import {
  antigravityErrorText, antigravityFailureLinks, needsAntigravityLogin,
  takeAntigravityResume, trustedAntigravityLink,
} from './antigravityRecovery';

test('verification and appeal actions accept only explicit Google links', () => {
  const links = antigravityFailureLinks('Failed\nVerify account: https://accounts.google.com/check\nAppeal: https://support.google.com/form');
  assert.equal(links.validation, 'https://accounts.google.com/check');
  assert.equal(links.appeal, 'https://support.google.com/form');
  for (const url of [
    'http://accounts.google.com/', 'https://accounts.google.com.example.test/path',
    'https://accounts.google.com@other.test', 'https://user@accounts.google.com',
    'https://support.google.com:12345/test', 'file:///etc/file', 'javascript:alert(0)',
    'https://docs.google.com/document/d/other',
  ]) {
    assert.equal(trustedAntigravityLink(url), null);
    assert.equal(antigravityFailureLinks('Verify account: ' + url).validation, null);
  }
});

test('error display and clipboard retain diagnostics and discard login material', () => {
  const message = antigravityErrorText(new Error('invalid_grant\nAuthorization: Bearer fake-secret\nCookie: cookie=fake-cookie; other=data\n{"refresh_token":"fake-refresh","access_token":"fake-access","id_token":"fake-id"}\nhttps://accounts.google.com/?code=fake-code&state=fake-state\npassword=fake-pass'));
  assert.match(message, /invalid_grant/);
  assert.doesNotMatch(message, /fake-|other=data/);
  assert.equal(antigravityErrorText('HTTP 403 Denied'), 'HTTP 403 Denied');
});

test('only a definite expired authorization offers a retry', () => {
  for (const value of ['HTTP 401 Unauthorized', 'invalid_grant: expired', 'ANTIGRAVITY_ACP_REAUTHORIZE']) {
    assert.ok(needsAntigravityLogin(value));
  }
  for (const value of ['quota exhausted', 'APP_PATH_MISSING_AFTER_SWITCH: invalid_grant', 'HTTP 403 VALIDATION_REQUIRED',
    'verification_required: invalid_grant', 'timeout 1401', 'ANTIGRAVITY_SWITCH_STATE_SAVE_FAILED: invalid_grant']) {
    assert.ok(!needsAntigravityLogin(value));
  }
});

test('cancelled or stale OAuth callbacks cannot retry another account or repeat an action', async () => {
  let calls = 0;
  const request = { accountId: 'a', resume: async () => { calls++; } };
  const ref = { current: request };
  assert.equal(takeAntigravityResume(ref, request, 'b'), null);
  assert.equal(takeAntigravityResume(ref, { ...request }, 'a'), null);
  await takeAntigravityResume(ref, request, 'a')?.resume?.();
  assert.equal(takeAntigravityResume(ref, request, 'a'), null);
  assert.equal(calls, 1);
});
