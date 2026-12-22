import test from 'node:test';
import assert from 'node:assert/strict';
import { loadHookModule } from '../../../tests/helpers/reactHookHarness';

const { projectRoutingCatalog: project } = loadHookModule(
  new URL('./CodexModelRoutingFields.tsx', import.meta.url),
  {
    '../../utils/platformMeta': {
      getPlatformLabel: (platform: string) => ({ antigravity: 'Antigravity', workbuddy: 'WorkBuddy' })[platform],
    },
    '../../utils/codexAccountDisplayName': {},
    '../../hooks/useEscClose': {},
    '../../services/codexService': {},
    '../../services/modelProviderUsageService': {},
    '../../types/instance': {},
    '../../utils/codexModelRoutingValue': {},
    '../SingleSelectDropdown': {},
    '../ModalErrorMessage': {},
  },
).exports;
const provider = {
  id: 'a', email: 'a@example.invalid', auth_mode: 'apikey', api_provider_name: 'Provider A',
  api_model_catalog: ['gemini-4-neon', 'vendor/custom'],
};
const route = { id: 'r', namespace: 'antigravity', providerAccountId: 'a', enabled: true };

test('mixed projection never consumes the service rows, order or default (#3796)', () => {
  const service = {
    models: [
      { model_id: 'workbuddy/deepseek', display_name: 'DeepSeek', default_reasoning_effort: 'max' },
      { model_id: 'gpt-6.3-astra', display_name: 'GPT' },
      { model_id: 'antigravity/gemini-4-neon', display_name: 'Gemini', context_window: 516000, auto_compact_token_limit: 464400 },
      { model_id: 'team/vendor/custom', display_name: 'My provider' },
    ],
    defaultModelId: 'antigravity/gemini-4-neon',
  };
  const original = structuredClone(service);
  const other = { ...route, namespace: 'other', selectedModels: ['vendor/custom'] };
  const view = project(service, undefined, [other], [provider], true);
  assert.deepEqual(Array.from(view.models, (m: { model_id: string }) => m.model_id), ['gpt-6.3-astra', 'other/vendor/custom']);
  assert.equal(view.defaultModelId, null);
  const edited = {
    models: [{ ...view.models[1], context_window: 123000 }, { ...view.models[0], display_name: 'Mixed GPT' }],
    defaultModelId: 'other/vendor/custom',
  };
  const reopened = project(service, JSON.parse(JSON.stringify(edited)), [other], [provider], true);
  assert.deepEqual(structuredClone(reopened), edited);
  assert.deepEqual(structuredClone(project(service, reopened, [other], [provider], false)), original);
  assert.deepEqual(service, original);
});

test('switching to a same-name route or changing its selection never mutates the pool', () => {
  const id = 'antigravity/gemini-4-neon';
  const pool = { models: [{ model_id: id, display_name: 'Pool', context_window: 516000 }], defaultModelId: id };
  const mixed = { models: [{ model_id: id, display_name: 'Route', context_window: 32000 }], defaultModelId: id };
  const active = project(pool, mixed, [route], [provider], true);
  assert.equal(active.models[0].display_name, 'Route');
  const changed = project(pool, active, [{ ...route, selectedModels: ['vendor/custom'] }], [provider], true);
  assert.equal(changed.models.length, 1);
  assert.equal(changed.models[0].model_id, 'antigravity/vendor/custom');
  assert.equal(changed.defaultModelId, null);
  assert.deepEqual(structuredClone(project(pool, changed, [], [provider], false)), pool);
  assert.equal(pool.models[0].context_window, 516000);
});
