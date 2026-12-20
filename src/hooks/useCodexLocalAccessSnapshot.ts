import { useCallback, useEffect, useRef, useState } from "react";
import { getCodexLocalAccessState } from "../services/codexLocalAccessService";
import type { CodexLocalAccessState } from "../types/codexLocalAccess";

export type LocalAccessReadError = "unavailable" | "timeout";

interface PendingRead {
  done: Promise<void>;
  finish: () => void;
  queued: boolean;
}

/** Account changes can arrive faster than a native snapshot. Publish the first
 * usable result and coalesce changes during that read into one more refresh. */
export function useCodexLocalAccessSnapshot() {
  const [localAccessState, commit] = useState<CodexLocalAccessState | null>(null);
  const [localAccessReadError, setError] = useState<LocalAccessReadError | null>(null);
  const pending = useRef<PendingRead | null>(null);

  const cancelRead = useCallback(() => {
    pending.current?.finish();
    pending.current = null;
  }, []);
  useEffect(() => cancelRead, [cancelRead]);

  const setLocalAccessState = useCallback((state: CodexLocalAccessState) => {
    // A member save or activation has a newer snapshot than any outstanding IPC.
    cancelRead();
    commit(state);
    setError(state.collection ? null : "unavailable");
  }, [cancelRead]);

  const reloadLocalAccessState = useCallback(function refresh(): Promise<void> {
    if (pending.current) {
      pending.current.queued = true;
      return pending.current.done;
    }
    let resolve!: () => void;
    const done = new Promise<void>((complete) => { resolve = complete; });
    const request: PendingRead = {
      done,
      queued: false,
      finish: () => { clearTimeout(timer); resolve(); },
    };
    pending.current = request;
    setError(null);

    // Native IPC cannot be cancelled. Retire the request on timeout so retry
    // starts a new read and late replies cannot overwrite it or a local save.
    const fail = (error: LocalAccessReadError) => {
      if (pending.current !== request) return;
      cancelRead();
      setError(error);
    };
    const timer = setTimeout(() => fail("timeout"), 10_000);
    void getCodexLocalAccessState().then((state) => {
      if (pending.current !== request) return;
      if (!state?.collection || !Array.isArray(state.collection.accountIds) ||
          typeof state.collection.apiKey !== "string") {
        fail("unavailable");
        return;
      }
      setLocalAccessState(state);
      if (request.queued) void refresh();
    }, () => fail("unavailable"));
    return done;
  }, [cancelRead, setLocalAccessState]);

  return { localAccessState, localAccessReadError, reloadLocalAccessState, setLocalAccessState };
}
