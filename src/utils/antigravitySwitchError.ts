import type { TFunction } from 'i18next';

export class AntigravityPostSwitchLaunchError extends Error {}

export function formatAntigravitySwitchError(t: TFunction, error: unknown): string {
  const raw = String(error).replace(/^Error:\s*/, '').trim();
  if (raw === 'ANTIGRAVITY_SWITCH_BUSY') return t('messages.antigravitySwitchBusy');
  if (raw === 'ANTIGRAVITY_SWITCH_PREPARATION_TIMEOUT') return t('messages.antigravitySwitchPrepareTimeout');
  if (raw === 'ANTIGRAVITY_WINDOWS_CREDENTIAL_STORE_CAPACITY') return t('messages.antigravityWindowsCredentialStoreCapacity');
  if (raw === 'ANTIGRAVITY_WINDOWS_CREDENTIAL_TOO_LARGE') return t('messages.antigravityWindowsCredentialTooLarge');
  if (raw === 'ANTIGRAVITY_IDE_INITIALIZATION_REQUIRED') return t('antigravityLaunch.initializeHint');
  if (raw.endsWith('ANTIGRAVITY_CLI_PROBE_TIMEOUT')) return t('accounts.oauth.cliProbeTimeout');
  if (raw.endsWith('ANTIGRAVITY_CLI_PROBE_INVALID_VERSION')) return t('accounts.oauth.cliProbeInvalidVersion');
  if (/ANTIGRAVITY_CLI_PROBE_(FAILED|IO)$/.test(raw)) return t('accounts.oauth.cliProbeFailed');
  if (raw.endsWith('ANTIGRAVITY_UNIFIED_CLI_REQUIRED') || raw === 'ANTIGRAVITY_QUOTA_CLI_REQUIRED') return t('accounts.oauth.unifiedCliRequired');
  if (raw.endsWith('ANTIGRAVITY_UNIFIED_CLI_OUTDATED') || raw === 'ANTIGRAVITY_QUOTA_CLI_OUTDATED') return t('accounts.oauth.unifiedCliOutdated');
  if (raw === 'ANTIGRAVITY_OAUTH_TIMEOUT') return t('common.shared.oauth.sessionTimeout');
  if (raw === 'ANTIGRAVITY_OAUTH_NETWORK') return t('common.shared.oauth.exchangeNetwork');
  if (raw === 'ANTIGRAVITY_OAUTH_EMPTY_CODE') return t('common.shared.oauth.emptyCode');
  if (raw === 'ANTIGRAVITY_OAUTH_ACCOUNT_MISMATCH') return t('common.shared.oauth.reauthorizationAccountMismatch');
  if (raw === 'ANTIGRAVITY_CLI_INCOMPATIBLE') return t('antigravityLaunch.isolatedVersion');
  if (raw === 'ANTIGRAVITY_CLI_PROFILE_FAILED') return t('antigravityLaunch.isolatedFailed');
  if (raw === 'ANTIGRAVITY_CLI_NOT_FOUND') return t('antigravityLaunch.cliMissing');
  if (raw === 'ANTIGRAVITY_ACP_REAUTHORIZE') return t('antigravityLaunch.standaloneAcpReauthorize');
  if (raw === 'ANTIGRAVITY_ACP_ACCOUNT_CHANGED') return t('antigravityLaunch.standaloneAcpAccountChanged');
  if (raw === 'ANTIGRAVITY_ACP_RELATIVE_HOME') return t('antigravityLaunch.standaloneAcpRelativeHome');
  if (raw === 'ANTIGRAVITY_T3CODE_NOT_FOUND') return t('antigravityLaunch.t3CodeNotFound');
  const googleOAuth = /^ANTIGRAVITY_OAUTH_GOOGLE_ERROR:\s*([\s\S]*)$/.exec(raw);
  if (googleOAuth) return t('accounts.oauth.googleCallbackError', { error: googleOAuth[1] });
  const terminal = /^ANTIGRAVITY_CLI_(SWITCHED_)?TERMINAL_FAILED:\s*([\s\S]*)$/.exec(raw);
  if (terminal) return t(terminal[1] ? 'antigravityLaunch.switchedTerminalFailed' : 'antigravityLaunch.terminalFailed', { error: terminal[2] });
  const partial = /^ANTIGRAVITY_SWITCH_STATE_SAVE_FAILED:\s*([\s\S]*)$/.exec(raw);
  if (partial) return t('messages.antigravitySwitchStateSaveFailed', { error: partial[1] });
  return error instanceof AntigravityPostSwitchLaunchError ? error.message : String(error);
}
