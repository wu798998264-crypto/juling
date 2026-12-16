import assert from 'node:assert/strict';
import test from 'node:test';
import type { ClientReloadResult } from '../../types/clientExtensions';
import { channelNotices, createReloadQueue, type ReloadNotices } from './reload';

const done = () => new Promise<void>((resolve) => setImmediate(resolve));
const success = (targetId: string): ClientReloadResult => ({
  targetId, desktop: 'accepted', cli: 'absent',
});

test('one reload per destination, rapid edits supersede stale acknowledgements without dropping another target', async () => {
  const sends: string[][] = [];
  const replies: ((r: ClientReloadResult[]) => void)[] = [];
  let view: ReloadNotices = new Map();
  const queue = createReloadQueue('mcp', async (_, ids) => {
    sends.push(ids);
    return new Promise((resolve) => replies.push(resolve));
  }, (v) => { view = v; });
  const clients = new Map([['one', 'codex']]);
  queue.apply(clients);
  queue.apply(clients);
  queue.apply(new Map([...clients, ['two', 'codex']]));
  assert.deepEqual(sends, [['one']]);
  replies.shift()!([success('one')]);
  await done();
  assert.deepEqual(sends, [['one'], ['one', 'two']]);
  assert.equal(view.get('one')?.[0].state, 'pending');
  replies.shift()!([success('two'), { ...success('one'), desktop: 'failed' }]);
  await done();
  assert.equal(view.get('one')?.[0].state, 'failed');
  assert.equal(view.get('two')?.[0].state, 'mcpAccepted');
  queue.retry();
  assert.deepEqual(sends[2], ['one']);
  queue.dismiss();
  replies.shift()!([success('one')]);
  await done();
  assert.equal(view.size, 0);
});

test('manual, watcher, absent and partially connected profiles never get a false success', async () => {
  let view: ReloadNotices = new Map();
  const queue = createReloadQueue('skills', async (_, ids) => {
    assert.deepEqual(ids, ['codex:1']);
    return [{...success('codex:1'), cli: 'unavailable'}];
  }, (v) => { view = v; });
  queue.apply(new Map([['codex:1', 'codex'], ['a', 'claude_code'], ['k', 'other']]));
  await done();
  assert.deepEqual(view.get('codex:1'), [
    { channel: 'desktop', state: 'skillsRefreshed' },
    { channel: 'cli', state: 'manual' },
  ]);
  assert.equal(view.get('a')?.[0].state, 'automatic');
  assert.equal(view.get('k')?.[0].state, 'manual');
  assert.equal(channelNotices('mcp', { ...success('x'), desktop: 'absent' })[0].state, 'nextStart');
  assert.equal(channelNotices('mcp')[0].state, 'failed');
  assert.deepEqual(channelNotices('mcp', { ...success('x'), cli: 'accepted' }),
    [{ state: 'mcpAccepted', channel: 'both' }]);
  assert.deepEqual(channelNotices('mcp', { ...success('x'), cli: 'failed' }), [
    { state: 'mcpAccepted', channel: 'desktop' },
    { state: 'failed', channel: 'cli' },
  ]);
});

test('a CLI acknowledgement never hides a required manual desktop refresh', () => {
  for (const kind of ['skills', 'mcp'] as const) {
    assert.deepEqual(channelNotices(kind, {targetId: 'codex', desktop: 'unavailable', cli: 'accepted'}), [
      {channel: 'desktop', state: 'manual'},
      {channel: 'cli', state: kind === 'skills' ? 'skillsRefreshed' : 'mcpAccepted'},
    ]);
  }
});

test('native config detection does not claim an RPC reply or run tools in a new session', () => {
  let view: ReloadNotices = new Map();
  const queue = createReloadQueue('mcp', async () => {
    assert.fail('A client with native file detection needs no external command');
  }, v => { view = v; });
  queue.apply(new Map([['k', 'kiro'], ['v', 'vscode'], ['d', 'claude_desktop']]));
  assert.equal(view.get('k')?.[0].state, 'automatic');
  assert.equal(view.get('v')?.[0].state, 'automatic');
  assert.equal(view.get('d')?.[0].state, 'manual');
});
