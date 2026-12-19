import assert from 'node:assert/strict';
import test from 'node:test';
import { deferred, loadHookModule, settlePromises } from '../../tests/helpers/reactHookHarness';

function setup() {
  const events = new EventTarget();
  const loads: ReturnType<typeof deferred<boolean>>[] = [];
  const hook = loadHookModule(new URL('./useAntigravityResetWakeup.ts', import.meta.url), {
    '../services/antigravityWakeupStateService': {
      WAKEUP_TASKS_UPDATED: 'wakeup-tasks-updated',
      loadAntigravityWakeupState: () => {
        const call = deferred<boolean>();
        loads.push(call);
        return call.promise;
      },
      hasActiveWakeupQuotaReset: (active: boolean) => active,
    },
  }, { window: events, console: { error() {} } });
  const render = (open: boolean) => hook.render(() => hook.exports.useAntigravityResetWakeup(open));
  const update = () => events.dispatchEvent(new Event('wakeup-tasks-updated'));
  return { hook, render, update, loads };
}

test('quota reset edits suspend interval changes and ignore out-of-order replies', async () => {
  const { hook, render, update, loads } = setup();
  assert.equal(render(true).checking, true);
  update();
  loads[1].resolve(true);
  await settlePromises();
  assert.equal(hook.flush().active, true);
  loads[0].resolve(false);
  await settlePromises();
  assert.equal(hook.flush().active, true);
  assert.equal(hook.flush().checking, false);
  update();
  assert.equal(hook.flush().checking, true);
  loads[2].reject(new Error('offline'));
  await settlePromises();
  assert.equal(hook.flush().checking, false);
  assert.equal(hook.flush().active, true);
  update();
  loads[3].resolve(false);
  await settlePromises();
  assert.equal(hook.flush().active, false);
  hook.unmount();
});

test('other platforms do not load wakeup state or reuse a closed popover response', async () => {
  const { hook, render, update, loads } = setup();
  assert.equal(render(false).checking, false);
  update();
  assert.equal(loads.length, 0);
  render(true);
  render(false);
  update();
  assert.equal(loads.length, 1);
  render(true);
  loads[0].resolve(true);
  await settlePromises();
  assert.equal(hook.flush().checking, true);
  assert.equal(hook.flush().active, false);
  loads[1].resolve(true);
  await settlePromises();
  assert.equal(hook.flush().active, true);
  assert.equal(render(false).active, false);
  hook.unmount();
  update();
  assert.equal(loads.length, 2);
});
