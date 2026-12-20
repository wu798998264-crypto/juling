import assert from 'node:assert/strict';
import test from 'node:test';
import { autoEnabled, enterGuide, guidePlatforms, nextStep, requestGuide, setAutoEnabled } from './model';
import { placeGuide } from './placement';
import { loadHookModule } from '../../../tests/helpers/reactHookHarness';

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

test('a launch dialog suspends the guide portal and restores the same step when closed', () => {
  const h = loadHookModule(new URL('./AccountGuide.tsx', import.meta.url), {
    'react-dom': { createPortal: (bubble: unknown) => bubble },
    'react-i18next': { useTranslation: () => ({ t: (key: string) => key }) },
    '../../types/platform': {}, '../../utils/platformMeta': {},
    './model': { enterGuide: () => 'add', nextStep },
    './placement': { placeGuide },
  }, { document: { body: {} } });
  const props = { platform: 'codex', open: false, suspended: false };
  h.render(() => h.exports.AccountGuide(props));
  const read = () => h.flush().props.children;
  assert.equal(read()[0].props['aria-expanded'], true);
  assert.equal(read()[1].props.className, 'juling-guide-bubble');
  read()[1].props.children[2].props.children[0].props.onClick();
  props.suspended = true;
  assert.equal(read()[0].props['aria-expanded'], false);
  assert.equal(read()[1], false);
  props.suspended = false;
  assert.equal(read()[1].props.children[0].props.children[1].props.children, 'accountGuide.use');
  read()[1].props.children[0].props.children[2].props.onClick();
  props.suspended = true;
  assert.equal(read()[1], false);
  props.suspended = false;
  assert.equal(read()[1], false);
  h.unmount();
});

test('long guidance fits above a bottom corner button without covering it', () => {
  const box = placeGuide({ top: 375, bottom: 400, width: 28, left: 320 }, 310, 550, 350, 410);
  assert.ok(box.left >= 12 && box.left + 310 <= 338);
  assert.ok(box.top >= 12 && box.top + box.maxHeight < 375);
});
