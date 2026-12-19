import { useEffect, useState } from 'react';
import {
  hasActiveWakeupQuotaReset,
  loadAntigravityWakeupState,
  WAKEUP_TASKS_UPDATED,
} from '../services/antigravityWakeupStateService';

// Both settings surfaces follow the same scheduler. Ignore stale reads across
// task edits, popover closes and StrictMode effect replays.
export function useAntigravityResetWakeup(enabled: boolean) {
  const [active, setActive] = useState(false);
  const [checking, setChecking] = useState(true);

  useEffect(() => {
    if (!enabled) {
      setActive(false);
      setChecking(true);
      return;
    }
    let revision = 0;
    const check = async () => {
      const current = ++revision;
      setChecking(true);
      try {
        const state = await loadAntigravityWakeupState();
        if (current === revision) setActive(hasActiveWakeupQuotaReset(state));
      } catch (error) {
        if (current === revision) console.error('[Antigravity] 检测配额重置任务失败', error);
      } finally {
        if (current === revision) setChecking(false);
      }
    };
    void check();
    window.addEventListener(WAKEUP_TASKS_UPDATED, check);
    return () => {
      revision++;
      window.removeEventListener(WAKEUP_TASKS_UPDATED, check);
    };
  }, [enabled]);

  return { active: enabled && active, checking: enabled && checking };
}
