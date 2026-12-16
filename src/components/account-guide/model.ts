import type { PlatformId } from '../../types/platform';

export const guidePlatforms = [
  'antigravity', 'codex', 'claude_manager', 'zed', 'github-copilot', 'windsurf',
  'kiro', 'cursor', 'codebuddy', 'codebuddy_cn', 'qoder', 'trae', 'trae_solo',
  'trae_cn', 'trae_solo_cn', 'workbuddy', 'workbuddy_ai', 'minimaxcode',
] as const satisfies readonly PlatformId[];

const prefix = 'juling.accountGuide.';
let requested: string | null = null;
export type Step = 'idle' | 'add' | 'method' | 'use';

function get(key: string) {
  try { return localStorage.getItem(prefix + key); } catch { return null; }
}

function put(key: string, value: string) {
  try { localStorage.setItem(prefix + key, value); } catch { /* Session-only help remains available. */ }
}

export function autoEnabled() { return get('auto') !== 'false'; }
export function setAutoEnabled(on: boolean) { put('auto', String(on)); }
export function requestGuide(platform: string) { requested = platform; }

export function enterGuide(platform: string, open: boolean): Step {
  if (open) return 'idle';
  const manual = requested === platform;
  if (manual) requested = null;
  if (!manual && (!autoEnabled() || get(platform))) return 'idle';
  put(platform, 'seen');
  return 'add';
}

export function nextStep(step: Step, open: boolean): Step {
  if (step === 'idle') return step;
  if (open) return 'method';
  return step === 'method' ? 'use' : step;
}
