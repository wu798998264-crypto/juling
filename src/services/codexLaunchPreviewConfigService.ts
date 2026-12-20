import type { CodexQuickConfig } from "../types/codex";
import { getCodexInstanceQuickConfig } from "./codexInstanceService";

export const CODEX_LAUNCH_PREVIEW_CONFIG_TIMEOUT =
  "CODEX_LAUNCH_PREVIEW_CONFIG_TIMEOUT";
export const CODEX_LAUNCH_PREVIEW_CONFIG_INCOMPLETE =
  "CODEX_LAUNCH_PREVIEW_CONFIG_INCOMPLETE";

// The same instance has a different model catalog in an API-pool preview.
const previewKey = (id: string, api: boolean) => JSON.stringify([id, api]);

function validateConfig(config: CodexQuickConfig): CodexQuickConfig {
  if (typeof config?.experimental_model_catalog_enabled !== "boolean" ||
      !Array.isArray(config.experimental_model_catalog_models) ||
      !config.experimental_model_catalog_models.every((model) =>
        typeof model?.model_id === "string" && typeof model.display_name === "string")) {
    // Never turn a truncated IPC reply into an editable, empty catalog.
    throw new Error(CODEX_LAUNCH_PREVIEW_CONFIG_INCOMPLETE);
  }
  return config;
}

interface ConfigServiceOptions {
  loader: (
    instanceId: string,
    apiServicePreview?: boolean,
  ) => Promise<CodexQuickConfig>;
  timeoutMs?: number;
  maxEntries?: number;
}

interface PendingRead {
  promise: Promise<CodexQuickConfig>;
  resolve: (config: CodexQuickConfig) => void;
  reject: (error: unknown) => void;
  timer?: ReturnType<typeof setTimeout>;
}

/** 启动预览只缓存实例配置快照；后台读超时不影响已有快照。 */
export function createCodexLaunchPreviewConfigService({
  loader,
  timeoutMs = 10_000,
  maxEntries = 20,
}: ConfigServiceOptions) {
  const cache = new Map<string, CodexQuickConfig>();
  const pendingReads = new Map<string, PendingRead>();

  const cacheConfig = (key: string, config: CodexQuickConfig) => {
    cache.delete(key);
    cache.set(key, config);
    while (cache.size > Math.max(1, maxEntries)) {
      const oldestId = cache.keys().next().value;
      if (oldestId === undefined) break;
      cache.delete(oldestId);
    }
  };

  const getCachedCodexLaunchPreviewConfig = (
    instanceId: string,
    apiServicePreview = false,
  ): CodexQuickConfig | null => {
    const key = previewKey(instanceId, apiServicePreview);
    const config = cache.get(key);
    if (!config) return null;
    // 最近打开的实例保留，避免多开实例的历史缓存无限增长。
    cache.delete(key);
    cache.set(key, config);
    return config;
  };

  const finishRead = (key: string, request: PendingRead): boolean => {
    if (pendingReads.get(key) !== request) return false;
    pendingReads.delete(key);
    clearTimeout(request.timer);
    return true;
  };

  const rememberCodexLaunchPreviewConfig = (
    instanceId: string,
    config: CodexQuickConfig,
    apiServicePreview = false,
  ): void => {
    const key = previewKey(instanceId, apiServicePreview);
    cacheConfig(key, validateConfig(config));
    const other = previewKey(instanceId, !apiServicePreview);
    cache.delete(other);
    const outdated = pendingReads.get(other);
    if (outdated && finishRead(other, outdated)) {
      outdated.reject(new Error("CODEX_LAUNCH_PREVIEW_CONFIG_CHANGED"));
    }
    const request = pendingReads.get(key);
    if (request && finishRead(key, request)) {
      // 保存结果比进行中的读取更新：让等待读取的界面也收到保存后的值。
      request.resolve(config);
    }
  };

  const loadCodexLaunchPreviewConfig = (
    instanceId: string,
    apiServicePreview = false,
  ): Promise<CodexQuickConfig> => {
    const key = previewKey(instanceId, apiServicePreview);
    const existing = pendingReads.get(key);
    if (existing) return existing.promise;

    let resolve!: PendingRead["resolve"];
    let reject!: PendingRead["reject"];
    const promise = new Promise<CodexQuickConfig>((onResolve, onReject) => {
      resolve = onResolve;
      reject = onReject;
    });
    const request: PendingRead = { promise, resolve, reject };
    pendingReads.set(key, request);
    request.timer = setTimeout(() => {
      if (!finishRead(key, request)) return;
      reject(new Error(CODEX_LAUNCH_PREVIEW_CONFIG_TIMEOUT));
    }, timeoutMs);

    // IPC 无法取消；身份检查防止超时、重试或保存后的旧结果覆盖新状态。
    void Promise.resolve()
      .then(() => loader(instanceId, apiServicePreview))
      .then(validateConfig)
      .then(
        (config) => {
          if (!finishRead(key, request)) return;
          cacheConfig(key, config);
          resolve(config);
        },
        (error: unknown) => {
          if (finishRead(key, request)) reject(error);
        },
      );
    return promise;
  };

  return {
    getCachedCodexLaunchPreviewConfig,
    loadCodexLaunchPreviewConfig,
    rememberCodexLaunchPreviewConfig,
  };
}

export const {
  getCachedCodexLaunchPreviewConfig,
  loadCodexLaunchPreviewConfig,
  rememberCodexLaunchPreviewConfig,
} = createCodexLaunchPreviewConfigService({ loader: getCodexInstanceQuickConfig });
