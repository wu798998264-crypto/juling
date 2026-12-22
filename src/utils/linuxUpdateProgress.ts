import type { UpdateRuntimeInfo } from '../types/updater';

export function isInAppUpdateSupported(
  info: UpdateRuntimeInfo | null | undefined,
): boolean {
  if (info?.platform === 'windows') return !info.windows_portable;
  if (!info || info.platform !== 'linux') {
    return true;
  }
  return info.linux_managed_install_supported || info.linux_install_kind === 'appimage';
}

export function canInstallUpdateInAppForRuntime(
  info: UpdateRuntimeInfo | null | undefined,
  requiresInstallDetection: boolean,
): boolean {
  if (!info) {
    return !requiresInstallDetection;
  }
  return isInAppUpdateSupported(info);
}
