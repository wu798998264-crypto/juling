import assert from "node:assert/strict";
import test from "node:test";
import { loadHookModule } from "../../../tests/helpers/reactHookHarness";

function gate() {
  const h = loadHookModule(new URL("./CodexApiLaunchGate.tsx", import.meta.url), {
    "react-i18next": { useTranslation: () => ({ t: (key: string) => key }) },
    "../AccountFormReadDialog": { AccountFormReadDialog: "read-dialog" },
  });
  const props = {
    hasCollection: false, updating: false, readError: null as string | null,
    onRetry: () => { retries++; }, onClose: () => { closed++; },
    children: () => { renders++; return "preview"; },
  };
  let retries = 0, closed = 0, renders = 0;
  h.render(() => h.exports.CodexApiLaunchGate(props));
  return { h, props, get counts() { return { retries, closed, renders }; } };
}

test("API play opens a closable read dialog, with retry only on failure and no early preview writes", () => {
  const p = gate();
  const initial = p.h.flush();
  assert.equal(initial.type, "read-dialog");
  assert.equal(initial.props.status, "loading");
  assert.equal(initial.props.loadingText, "codex.launchPreview.serviceLoading");
  for (const [error, key] of [["timeout", "serviceTimeout"], ["unavailable", "serviceUnavailable"]]) {
    p.props.readError = error;
    const failed = p.h.flush();
    assert.equal(failed.props.status, "failed");
    assert.equal(failed.props.error, "codex.launchPreview." + key);
    failed.props.onRetry();
  }
  p.h.flush().props.onClose();
  assert.deepEqual(p.counts, { retries: 2, closed: 1, renders: 0 });
  p.h.unmount();
});

test("API play waits for an earlier mutation and keeps an already-open draft mounted during activation", () => {
  const p = gate();
  p.props.hasCollection = true;
  p.props.updating = true;
  assert.equal(p.h.flush().props.loadingText, "codex.launchPreview.serviceUpdating");
  assert.equal(p.counts.renders, 0);
  p.props.updating = false;
  assert.equal(p.h.flush(), "preview");
  p.props.updating = true;
  assert.equal(p.h.flush(), "preview");
  p.h.unmount();
});
