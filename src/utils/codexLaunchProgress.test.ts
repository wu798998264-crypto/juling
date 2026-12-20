import assert from 'node:assert/strict';
import test from 'node:test';
import { codexLaunchErrorKey, codexProgressStatusKey, mapCodexSwitchProgressToLaunch } from './codexLaunchProgress.ts';

test('account and instance progress reserve the refresh label for a credential refresh', () => {
  const status = 'warning';
  const refresh = 'codex.switchProgress.status.warning';
  const attention = 'codex.switchProgress.needsAttention';
  const step = { id: 'accessToken', status, details: { refreshDue: true } } as const;
  assert.equal(codexProgressStatusKey(step, 'running'), refresh);
  const mapped = mapCodexSwitchProgressToLaunch({
    accountId: 'example', step: step.id, stepStatus: step.status, details: step.details,
  });
  assert.equal(codexProgressStatusKey({
    id: mapped!.step!, status: mapped!.stepStatus!, details: mapped!.details,
  }, 'running'), refresh);
  assert.equal(codexProgressStatusKey({
    id: 'checkAccount', status, details: { refreshRequired: true },
  }, 'running'), refresh);
  for (const id of ['startClient', 'checkOccupancy', 'writeProfile', 'accessToken', 'checkAccount']) {
    assert.equal(codexProgressStatusKey({ id, status, details: {} }, 'running'), attention);
  }
  for (const next of ['pending', 'running', 'completed', 'error', 'skipped'] as const) {
    assert.equal(codexProgressStatusKey({ id: 'startClient', status: next, details: {} }, 'completed'),
      `codex.switchProgress.status.${next}`);
  }
});

test('Store entry errors, desktop login and ordinary launch failures stay distinct', () => {
  for (const detail of [
    'CODEX_STORE_GUI_COMPANION_ONLY',
    'PowerShell launch/probe failed: stderr=Ambiguous registered Codex GUI applications',
    'CODEX_MANAGED_STORE_LAUNCH_UNSAFE:powershell_error=CODEX_STORE_GUI_AMBIGUOUS; launch_stage=registration',
  ]) {
    assert.equal(codexLaunchErrorKey(new Error(detail)), 'codex.launchErrors.storeEntryUnavailable');
  }
  assert.equal(codexLaunchErrorKey('检查绑定账号: 请在 Codex 官方客户端登录。聚灵的独立授权仅用于聚灵账号管理和本地 API 服务。'), 'codex.launchErrors.desktopLoginRequired');
  assert.equal(codexLaunchErrorKey('CODEX_MANAGED_STORE_LAUNCH_UNSAFE:launch_stage=confirmation'), null);
});

test('lifecycle and proxy failures remain distinct from authorization errors', () => {
  assert.equal(codexLaunchErrorKey('CODEX_SWITCH_BINDING_FAILED'), 'codex.launchErrors.bindingFailed');
  assert.equal(codexLaunchErrorKey(new Error('CODEX_PROCESS_SCAN_FAILED')), 'codex.launchErrors.processScanFailed');
  assert.equal(codexLaunchErrorKey('PROXY_ENTRY_PORT_UNAVAILABLE'), 'codex.launchErrors.proxyEntryFailed');
  assert.equal(codexLaunchErrorKey('CODEX_PROXY_DOTENV_UNAVAILABLE'), 'codex.launchErrors.proxyEnvUnavailable');
  assert.equal(codexLaunchErrorKey('CODEX_PROXY_DOTENV_CHANGED'), 'codex.launchErrors.proxyEnvChanged');
  assert.equal(codexLaunchErrorKey('CODEX_PROXY_DOTENV_STOP_FAILED'), 'codex.launchErrors.proxyEnvStopFailed');
  assert.equal(codexLaunchErrorKey('CODEX_SWITCH_AUTH_REQUIRED:{}'), null);
  assert.equal(codexLaunchErrorKey('unknown error or private diagnostic data'), null);
});

test('client proxy setup failures explain the route problem instead of requesting reauthorization', () => {
  assert.equal(codexLaunchErrorKey('CLIENT_PROXY_BOUND_OAUTH_MISSING'), 'codex.proxy.boundAccountUnavailable');
  assert.equal(codexLaunchErrorKey(new Error('CLIENT_PROXY_BOUND_PROXY_MISSING')), 'codex.proxy.boundProxyUnavailable');
  assert.equal(codexLaunchErrorKey('CLIENT_PROXY_STALE'), 'codex.proxy.sourceUnavailable');
  assert.equal(codexLaunchErrorKey('CLIENT_PROXY_STORAGE'), 'codex.proxy.runtimeReadFailed');
  assert.equal(codexLaunchErrorKey('CLIENT_PROXY_TIMEOUT'), 'codex.proxy.operationTimeout');
  assert.equal(codexLaunchErrorKey('CLIENT_PROXY_FAILED'), 'codex.proxy.saveFailed');
  assert.equal(codexLaunchErrorKey('CLIENT_PROXY_STALE https://user:secret@private.invalid'), null);
  assert.equal(codexLaunchErrorKey('toString'), null);
});

test('session rollback failure keeps contextual diagnostics out of the launch dialog', () => {
  assert.equal(codexLaunchErrorKey('Session repair: CODEX_SESSION_VISIBILITY_ROLLBACK_FAILED: disk error'), 'codex.launchErrors.sessionRestoreFailed');
});

test('maps account overview access_token progress to shared launch fields', () => {
  const result = mapCodexSwitchProgressToLaunch({
    accountId: 'account-1',
    step: 'accessToken',
    stepStatus: 'completed',
    details: {
      expiresAt: 1_800_000_000,
      refreshDue: false,
    },
  });

  assert.equal(result?.step, 'checkAccount');
  assert.deepEqual(result?.details, {
    accountId: 'account-1',
    accessTokenExpiresAt: 1_800_000_000,
    accessTokenRefreshDue: false,
  });
});

test('preserves id_token details and normalizes refresh progress into the shared launch protocol', () => {
  const idToken = mapCodexSwitchProgressToLaunch({
    accountId: 'account-1',
    step: 'idToken',
    details: { expiresAt: 1_800_003_600, refreshDue: true },
  });
  const refresh = mapCodexSwitchProgressToLaunch({
    accountId: 'account-1',
    step: 'refreshTokens',
    details: {
      required: true,
      tokenGenerationChanged: true,
      accessTokenExpiresAt: 1_800_010_000,
      idTokenExpiresAt: 1_800_006_000,
    },
  });

  assert.deepEqual(idToken?.details, {
    accountId: 'account-1',
    expiresAt: 1_800_003_600,
    refreshDue: true,
  });
  assert.deepEqual(refresh?.details, {
    accountId: 'account-1',
    refreshRequired: true,
    tokenGenerationChanged: true,
    accessTokenExpiresAt: 1_800_010_000,
    idTokenExpiresAt: 1_800_006_000,
  });
});

test('rejects switch events without a target account', () => {
  assert.equal(mapCodexSwitchProgressToLaunch({ step: 'accessToken' }), null);
});

test('account proxy startup checks are retryable setup failures', () => {
  assert.equal(codexLaunchErrorKey('PROXY_ENV_CHANGED'), 'codex.proxy.launch.envChanged');
  assert.equal(codexLaunchErrorKey('PROXY_ENV_STORAGE'), 'codex.proxy.launch.envStorage');
  assert.equal(codexLaunchErrorKey('PROXY_ENV_UNSUPPORTED'), 'codex.proxy.launch.envUnsupported');
  assert.equal(codexLaunchErrorKey('PROXY_LAUNCH_STOP_FAILED'), 'codex.proxy.launch.stopFailed');
});

test('country checks warn without being classified as authorization failures', () => {
  assert.equal(codexLaunchErrorKey('PROXY_COUNTRY_MISMATCH:JP:SG'), 'codex.proxy.country.mismatch');
  assert.equal(codexLaunchErrorKey('PROXY_COUNTRY_UNAVAILABLE'), 'codex.proxy.country.unavailable');
  assert.equal(codexLaunchErrorKey('PROXY_COUNTRY_ROUTE_UNKNOWN'), 'codex.proxy.country.routeUnknown');
});
