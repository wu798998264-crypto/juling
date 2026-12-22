import type { WorkbuddyAccount } from '../types/workbuddy';

export function isWorkbuddyAuthError(error: unknown): boolean {
  const message = error && typeof error === 'object' && 'message' in error ? error.message : error;
  return message === 'WORKBUDDY_REAUTH_REQUIRED';
}

export function workbuddyNeedsReauthorization(account: WorkbuddyAccount): boolean {
  return account.status === 'expired' || account.status === 'reauth_required'
    || account.status === 'reauthorization_required' || isWorkbuddyAuthError(account.quota_query_last_error);
}
