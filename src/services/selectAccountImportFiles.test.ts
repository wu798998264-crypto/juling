import assert from 'node:assert/strict';
import test from 'node:test';
import { loadHookModule } from '../../tests/helpers/reactHookHarness';

test('account import selects JSON files explicitly and cancels without importing', async () => {
  for (const [selection, expected] of [
    [null, []], [[], []], ['chosen.json', ['chosen.json']],
    [['second.json', 'first.json'], ['second.json', 'first.json']],
  ]) {
    let dialogs = 0;
    const h = loadHookModule(new URL('./selectAccountImportFiles.ts', import.meta.url), {
      '@tauri-apps/plugin-dialog': { open(options: { multiple: boolean; directory: boolean }) {
        assert.equal(options.multiple, true);
        assert.equal(options.directory, false);
        dialogs++;
        return selection;
      } },
    });
    assert.deepEqual(Array.from(await h.exports.selectAccountImportFiles()), expected);
    assert.equal(dialogs, 1);
  }
});
