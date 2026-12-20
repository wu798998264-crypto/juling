import { useEffect, useState, type ReactElement } from "react";
import { useTranslation } from "react-i18next";
import type { LocalAccessReadError } from "../../hooks/useCodexLocalAccessSnapshot";
import { AccountFormReadDialog } from "../AccountFormReadDialog";

interface Props {
  hasCollection: boolean;
  updating: boolean;
  readError: LocalAccessReadError | null;
  onRetry: () => void;
  onClose: () => void;
  children: () => ReactElement;
}

/** Wait only on entry. A write made inside an open preview (including
 * activation itself) must not unmount the editor or discard its draft. */
export function CodexApiLaunchGate({ hasCollection, updating, readError, onRetry, onClose, children }: Props) {
  const { t } = useTranslation();
  const ready = hasCollection && !updating;
  const [opened, setOpened] = useState(ready);
  useEffect(() => {
    if (ready) setOpened(true);
  }, [ready]);
  if (hasCollection && (opened || ready)) return children();

  const failed = !updating && readError;
  return (
    <AccountFormReadDialog
      title={t("codex.launchPreview.title")}
      status={failed ? "failed" : "loading"}
      loadingText={t(updating ? "codex.launchPreview.serviceUpdating" : "codex.launchPreview.serviceLoading")}
      error={failed ? t(failed === "timeout"
        ? "codex.launchPreview.serviceTimeout" : "codex.launchPreview.serviceUnavailable") : null}
      onRetry={onRetry}
      onClose={onClose}
    />
  );
}
