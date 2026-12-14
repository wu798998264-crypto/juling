import assert from 'node:assert/strict';
import test from 'node:test';
import { getModelDisplayName } from './modelNames';
import { getCodexModelContextTemplate } from './codexModelContext';

test('official models without a compact limit use 90% of the default window, not the maximum', () => {
  assert.deepEqual(getCodexModelContextTemplate('gpt-6.3-astra'), {
    context_window: 272000, max_context_window: 872000, auto_compact_token_limit: 244800,
  });
  assert.equal(getCodexModelContextTemplate('gpt-6.2-sol')?.auto_compact_token_limit, 450000);
  assert.equal(getCodexModelContextTemplate('unknown-model'), undefined);
});

test('the model selector uses the same GPT-6.3 Astra name as the wakeup preset', () => {
  assert.equal(getModelDisplayName('gpt-6.3-astra'), 'GPT-6.3 Astra');
});
