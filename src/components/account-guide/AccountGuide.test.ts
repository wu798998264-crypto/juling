import assert from 'node:assert/strict';
import test from 'node:test';
import { autoEnabled, enterGuide, guidePlatforms, nextStep, requestGuide, setAutoEnabled } from './model';
import { placeGuide } from './placement';

test('first visit, replay and disabled preference are independent across account pages', () => {
  const old = Object.getOwnPropertyDescriptor(globalThis, 'localStorage');
  const storage = new Map<string, string>();
  Object.defineProperty(globalThis, 'localStorage', { configurable: true, value: {
    getItem: (k: string) => storage.get(k) ?? null,
    setItem: (k: string, v: string) => storage.set(k, v),
  } });
  try {
    assert.equal(autoEnabled(), true);
    assert.equal(enterGuide('codex', true), 'idle');
    for (const key of guidePlatforms) {
      assert.equal(enterGuide(key, false), 'add');
      assert.equal(enterGuide(key, false), 'idle');
    }
    setAutoEnabled(false);
    assert.equal(enterGuide('claude_cli', false), 'idle');
    requestGuide('codex');
    assert.equal(enterGuide('kiro', false), 'idle');
    assert.equal(enterGuide('codex', false), 'add');
    assert.equal(enterGuide('codex', false), 'idle');
    assert.equal(autoEnabled(), false);
  } finally {
    if (old) Object.defineProperty(globalThis, 'localStorage', old);
    else Reflect.deleteProperty(globalThis, 'localStorage');
  }
});

test('the guide follows the user and leaves a dismissed dialog alone', () => {
  assert.equal(nextStep('add', true), 'method');
  assert.equal(nextStep('method', false), 'use');
  assert.equal(nextStep('idle', true), 'idle');
  assert.equal(nextStep('idle', false), 'idle');
});

test('long guidance fits above a bottom corner button without covering it', () => {
  const box = placeGuide({ top: 375, bottom: 400, width: 28, left: 320 }, 310, 550, 350, 410);
  assert.ok(box.left >= 12 && box.left + 310 <= 338);
  assert.ok(box.top >= 12 && box.top + box.maxHeight < 375);
});
