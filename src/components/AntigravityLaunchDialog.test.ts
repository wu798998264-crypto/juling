import assert from 'node:assert/strict';
import test from 'node:test';
import { Children, isValidElement, type ReactNode } from 'react';
import { loadHookModule, settlePromises } from '../../tests/helpers/reactHookHarness';

type ControlProps = {
  children?: ReactNode;
  disabled?: boolean;
  title?: string;
  type?: string;
  'aria-label'?: string;
  onChange?: (event: { currentTarget: { checked: boolean } }) => void;
  onClick?: () => void;
};

function findControls<Props extends { children?: ReactNode } = ControlProps>(node: ReactNode, tag: string): Props[] {
  if (!isValidElement<Props>(node)) return [];
  return [
    ...(node.type === tag ? [node.props] : []),
    ...Children.toArray(node.props.children).flatMap((child) => findControls<Props>(child, tag)),
  ];
}

function loadLaunchDialog(invoke = async (_command: string, _args: Record<string, unknown>) => {}) {
  const noop = () => {};
  const error = {
    message: null as string | null,
    clear() { this.message = null; },
    report(message: string) { this.message = message; },
  };
  return loadHookModule(new URL('./AntigravityLaunchDialog.tsx', import.meta.url), {
    '@tauri-apps/api/core': { invoke },
    'react-dom': { createPortal: (node: ReactNode) => node },
    'react-i18next': { useTranslation: () => ({ t: (key: string) => key }) },
    '../hooks/useModalFocusTrap': { useModalFocusTrap: noop },
    '../hooks/useEscClose': { useEscCloseTopmost: noop },
    '../hooks/useDurableUiSetting': { useDurableUiSetting: () => undefined },
    '../hooks/useLaunchTerminalOptions': { useLaunchTerminalOptions: () => ({ terminalOptions: [] }) },
    '../utils/durableUiSettings': { previewDurableUiSetting: noop },
    './AntigravityClientIcon': { AntigravityClientIcon: () => null },
    '../hooks/useAntigravityIdeInitialization': { useAntigravityIdeInitialization: () => ({ phase: 'ready' }) },
    '../services/accountService': { getAntigravityCliLaunchCommand: noop },
    '../utils/windowsOperationDialog': { presentWindowsOperationError: noop },
    './CliLaunchFields': { CliLaunchFields: 'cli-fields' },
    './ModalErrorMessage': { ModalErrorMessage: () => null, useModalErrorState: () => error },
    './PlatformLaunchPathField': { PlatformLaunchPathField: 'path-field' },
    '../utils/platformMeta': { renderPlatformIcon: () => null },
  }, { document: { body: {} } });
}

function actionButton(node: ReactNode, label: string) {
  return findControls(node, 'button').find(({ children }) => Children.toArray(children).includes(label));
}

test('isolated launch bypasses shared operations and retries with the latest directory', async (t) => {
  const calls: string[] = [];
  const fixture = loadLaunchDialog(async (command, args) => {
    calls.push(command);
    assert.deepEqual(Object.keys(args).sort(), ['accountId', 'terminal', 'workingDir']);
    assert.equal(args.accountId, 'other');
    if (calls.length === 1) throw 'ANTIGRAVITY_CLI_NOT_FOUND';
    assert.equal(args.workingDir, '/project');
  });
  t.after(fixture.unmount);
  const node = fixture.render(() => fixture.exports.AntigravityLaunchDialog({
    initialClient: 'cli',
    accountId: 'other',
    onLaunch: async () => { calls.push('shared'); },
    onSwitchOnly: async () => { calls.push('switch'); },
    onPrepareCopy: async () => { calls.push('copy'); },
    onClose: () => { calls.push('close'); },
  }));
  const [isolate] = findControls(node, 'input');
  assert.ok(actionButton(node, 'antigravityLaunch.switchOnly'));
  isolate.onChange?.({ currentTarget: { checked: true } });
  const isolated = fixture.flush();
  assert.equal(findControls(isolated, 'input').length, 1);
  assert.equal(actionButton(isolated, 'antigravityLaunch.switchOnly'), undefined);
  assert.equal(actionButton(isolated, 'antigravityLaunch.switchAndCopy'), undefined);
  type Fields = { children?: ReactNode; workingDir: { onChange: (value: string) => void }; onCustomCommandChange?: unknown };
  const [fields] = findControls<Fields>(isolated, 'cli-fields');
  assert.equal(fields.onCustomCommandChange, undefined);
  const launch = actionButton(isolated, 'antigravityLaunch.launchIsolated');
  assert.ok(launch?.onClick);
  launch.onClick();
  launch.onClick();
  await settlePromises();
  assert.deepEqual(calls, ['launch_isolated_antigravity_cli']);
  fields.workingDir.onChange('/project');
  const [path] = findControls<{ children?: ReactNode; recovery: boolean; onSaved: () => void }>(fixture.flush(), 'path-field');
  assert.equal(path.recovery, true);
  path.onSaved();
  await settlePromises();
  assert.deepEqual(calls, ['launch_isolated_antigravity_cli', 'launch_isolated_antigravity_cli', 'close']);
});

test('shared CLI remains the default and an unbound instance cannot silently fall back', async (t) => {
  const calls: string[] = [];
  const fixture = loadLaunchDialog();
  t.after(fixture.unmount);
  const render = (accountId?: string) => fixture.render(() => fixture.exports.AntigravityLaunchDialog({
    initialClient: 'cli',
    accountId,
    onLaunch: async () => { calls.push('shared'); },
    onClose: () => { calls.push('close'); },
  }));
  assert.equal(findControls(render(), 'input').length, 0);
  const shared = render('other');
  assert.ok(actionButton(shared, 'instances.launchDialog.runInTerminal'));
  findControls(shared, 'input')[0].onChange?.({ currentTarget: { checked: true } });
  const unbound = render();
  const launch = actionButton(unbound, 'antigravityLaunch.launchIsolated');
  assert.equal(launch?.disabled, true);
  launch?.onClick?.();
  await settlePromises();
  assert.deepEqual(calls, []);
  findControls(unbound, 'input')[0].onChange?.({ currentTarget: { checked: false } });
  actionButton(fixture.flush(), 'instances.launchDialog.runInTerminal')?.onClick?.();
  await settlePromises();
  assert.deepEqual(calls, ['shared', 'close']);
});

test('an explicit login denial offers authorization and waits for that action to resume', async (t) => {
  const fixture = loadLaunchDialog();
  t.after(fixture.unmount);
  const calls: string[] = [];
  const retries: Array<() => Promise<void>> = [];
  const dialog = fixture.render(() => fixture.exports.AntigravityLaunchDialog({
    initialClient: 'cli',
    accountId: 'other',
    onLaunch: async (client: string) => {
      calls.push(client);
      if (calls.length === 1) throw new Error('invalid_grant');
    },
    onReauthorize: (resume: () => Promise<void>) => retries.push(resume),
    onClose: () => calls.push('close'),
  }));
  assert.equal(actionButton(dialog, 'common.reauthorize'), undefined);
  actionButton(dialog, 'instances.launchDialog.runInTerminal')?.onClick?.();
  await settlePromises();
  const authorize = actionButton(fixture.flush(), 'common.reauthorize');
  assert.ok(authorize?.onClick);
  assert.equal(retries.length, 0);
  authorize.onClick();
  assert.equal(retries.length, 1);
  assert.deepEqual(calls, ['cli']);
  await retries[0]();
  assert.deepEqual(calls, ['cli', 'cli']);
});

test('launch failures with an uncertain outcome never offer an automatic retry after login', async (t) => {
  for (const reason of ['gateway timeout', 'SWITCH_STATE_SAVE_FAILED: invalid_grant']) {
    const fixture = loadLaunchDialog();
    t.after(fixture.unmount);
    let launches = 0;
    const dialog = fixture.render(() => fixture.exports.AntigravityLaunchDialog({
      initialClient: 'cli',
      accountId: 'other',
      onLaunch: async () => { launches++; throw new Error(reason); },
      onReauthorize: () => assert.fail('unexpected authorization'),
      onClose: () => assert.fail('unexpected close'),
    }));
    actionButton(dialog, 'instances.launchDialog.runInTerminal')?.onClick?.();
    await settlePromises();
    assert.equal(launches, 1);
    assert.equal(actionButton(fixture.flush(), 'common.reauthorize'), undefined);
  }
});
