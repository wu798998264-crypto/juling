import assert from "node:assert/strict";
import test from "node:test";
import { deferred, loadHookModule, settlePromises } from "../../tests/helpers/reactHookHarness";
import type { CodexLocalAccessState } from "../types/codexLocalAccess";

const snapshot = (id: string) => ({
  collection: { accountIds: [id], apiKey: "fixture" },
} as CodexLocalAccessState);

function harness() {
  const reads: ReturnType<typeof deferred<CodexLocalAccessState>>[] = [];
  const timers = new Set<() => void>();
  const h = loadHookModule(new URL("./useCodexLocalAccessSnapshot.ts", import.meta.url), {
    "../services/codexLocalAccessService": {
      getCodexLocalAccessState() {
        const pending = deferred<CodexLocalAccessState>();
        reads.push(pending);
        return pending.promise;
      },
    },
  }, {
    setTimeout(fn: () => void, delay: number) {
      assert.equal(delay, 10_000);
      timers.add(fn);
      return fn;
    },
    clearTimeout(fn: () => void) { timers.delete(fn); },
  });
  h.render(h.exports.useCodexLocalAccessSnapshot);
  return { h, timers, reads, read: h.flush };
}

test("twenty account updates publish the first usable snapshot and queue only one fresh read", async () => {
  const p = harness();
  const first = p.read().reloadLocalAccessState();
  for (let i = 0; i < 20; i++) assert.equal(p.read().reloadLocalAccessState(), first);
  assert.equal(p.reads.length, 1);
  assert.equal(p.timers.size, 1);
  const ready = snapshot("a");
  p.reads[0].resolve(ready);
  await first;
  assert.equal(p.read().localAccessState, ready);
  assert.equal(p.reads.length, 2);
  const latest = snapshot("b");
  p.reads[1].resolve(latest);
  await settlePromises();
  assert.equal(p.read().localAccessState, latest);
  assert.equal(p.reads.length, 2);
  assert.equal(p.timers.size, 0);
  p.h.unmount();
});

test("a saved pool invalidates both the pending status read and queued refresh", async () => {
  const p = harness();
  const pending = p.read().reloadLocalAccessState();
  void p.read().reloadLocalAccessState();
  const saved = snapshot("saved");
  p.read().setLocalAccessState(saved);
  await pending;
  assert.equal(p.timers.size, 0);
  p.reads[0].resolve(snapshot("before"));
  await settlePromises();
  assert.equal(p.read().localAccessState, saved);
  assert.equal(p.reads.length, 1);
  p.h.unmount();
});

test("a stalled read can be retried immediately and late results cannot replace the retry", async () => {
  const p = harness();
  const pending = p.read().reloadLocalAccessState();
  void p.read().reloadLocalAccessState();
  [...p.timers][0]();
  await pending;
  assert.equal(p.read().localAccessReadError, "timeout");
  assert.equal(p.reads.length, 1);
  const retry = p.read().reloadLocalAccessState();
  assert.equal(p.read().localAccessReadError, null);
  const latest = snapshot("retry");
  p.reads[1].resolve(latest);
  await retry;
  p.reads[0].resolve(snapshot("late"));
  await settlePromises();
  assert.equal(p.read().localAccessState, latest);
  assert.equal(p.read().localAccessReadError, null);
  assert.equal(p.timers.size, 0);
  p.h.unmount();
});

test("a failed or incomplete read keeps the existing pool and cannot replace it with an empty one", async () => {
  const p = harness();
  const saved = snapshot("saved");
  p.read().setLocalAccessState(saved);
  const failed = p.read().reloadLocalAccessState();
  p.reads[0].reject(new Error("read failed"));
  await failed;
  assert.equal(p.read().localAccessReadError, "unavailable");
  for (const collection of [null, {}, { apiKey: "" }, { accountIds: [] }]) {
    const retry = p.read().reloadLocalAccessState();
    p.reads[p.reads.length - 1].resolve({ collection } as CodexLocalAccessState);
    await retry;
    assert.equal(p.read().localAccessState, saved);
    assert.equal(p.read().localAccessReadError, "unavailable");
  }
  const recovered = p.read().reloadLocalAccessState();
  const empty = snapshot("empty");
  empty.collection!.accountIds = [];
  p.reads[p.reads.length - 1].resolve(empty);
  await recovered;
  assert.equal(p.read().localAccessState, empty);
  assert.equal(p.read().localAccessReadError, null);
  p.h.unmount();
});

test("effect cleanup retires pending native reads without leaking a timer or starting a queued read", async () => {
  const p = harness();
  const pending = p.read().reloadLocalAccessState();
  void p.read().reloadLocalAccessState();
  p.h.replayEffects();
  await pending;
  const fresh = p.read().reloadLocalAccessState();
  p.reads[0].reject(new Error("late"));
  await settlePromises();
  assert.equal(p.read().localAccessReadError, null);
  assert.equal(p.timers.size, 1);
  p.h.unmount();
  await fresh;
  p.reads[1].resolve(snapshot("late"));
  await settlePromises();
  assert.equal(p.reads.length, 2);
  assert.equal(p.timers.size, 0);
  assert.equal(p.h.flushPending(), undefined);
});
