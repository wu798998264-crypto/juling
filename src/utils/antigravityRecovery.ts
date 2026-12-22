const trustedHosts = new Set([
  'accounts.google.com', 'support.google.com', 'myaccount.google.com',
  'antigravity.google', 'antigravity.google.com', 'docs.google.com',
]);

/** Only offer explicit HTTPS actions on the provider's own verification pages. */
export function trustedAntigravityLink(raw: string | null | undefined): string | null {
  if (!raw) return null;
  try {
    const url = new URL(raw);
    if (url.protocol !== 'https:' || url.username || url.password || url.port || !trustedHosts.has(url.hostname)) {
      return null;
    }
    if (url.hostname === 'docs.google.com' && !url.pathname.startsWith('/forms/')) return null;
    return url.href;
  } catch {
    return null;
  }
}

export function antigravityErrorText(error: unknown): string {
  const raw = error instanceof Error ? error.message : String(error ?? '');
  return raw
    .replace(/(\b(?:cookie|set-cookie)\s*:\s*)[^\r\n]*/gi, '$1[redacted]')
    .replace(/\b(Bearer|Basic)\s+[^\s'",;]+/gi, '$1 [redacted]')
    .replace(/(["']?\b(?:access_token|refresh_token|id_token|oauth_token|client_secret|api[_-]?key|password|two_factor_secret|auth_code|authorization_code|code_verifier|session_token|token)["']?\s*[:=]\s*)(?:"[^"]*"|'[^']*'|[^\s&,;}\]]+)/gi, '$1[redacted]')
    .replace(/([?&#](?:code|state|key|signature|authuser|email|login_hint)=)[^&\s'"]+/gi, '$1[redacted]')
    .replace(/\b(?:ya29\.|1\/\/|sk-)[a-zA-Z0-9._~-]{8,}/g, '[redacted]')
    .replace(/\beyJ[\w-]+\.[\w-]+\.[\w-]+/g, '[redacted]')
    .trim();
}

export function antigravityFailureLinks(message: string | undefined | null) {
  const link = (label: RegExp) => trustedAntigravityLink(label.exec(message ?? '')?.[1]);
  return {
    validation: link(/^Verify account:\s*(https:\/\/[^\s]+)\s*$/im),
    appeal: link(/^Appeal:\s*(https:\/\/[^\s]+)\s*$/im),
  };
}

/** Offer login for an explicit denial only. Do not re-run an already applied action. */
export function needsAntigravityLogin(error: unknown): boolean {
  const text = String(error ?? '');
  return !/validation_required|verification_required|tos_violation|after_switch|switched_|switch_state_save_failed/i.test(text)
    && /\binvalid_grant\b|\bANTIGRAVITY_(?:ACP_REAUTHORIZE|REAUTH_REQUIRED|UNIFIED_LOGIN_UNAVAILABLE)\b|(?:^|\bHTTP(?:\/\d(?:\.\d)?)?\s+)401(?:\s+Unauthorized\b|$)/i.test(text);
}

export type AntigravityReauthorization = { accountId: string; resume?: () => Promise<void> };

/** Consume the action before awaiting it so double callbacks cannot repeat work. */
export function takeAntigravityResume(
  ref: { current: AntigravityReauthorization | null },
  request: AntigravityReauthorization,
  accountId: string,
) {
  if (ref.current !== request || request.accountId !== accountId) return null;
  ref.current = null;
  return request;
}
