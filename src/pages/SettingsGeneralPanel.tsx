import { MenuBarLeftClickSetting } from '../components/MenuBarLeftClickSetting';
import { normalizeLanguage } from '../i18n';
import { SettingsAccountTransferSection } from '../components/SettingsAccountTransferSection';
import './settings/Settings.css';
import { AlertCircle, RefreshCw } from 'lucide-react';
import type { SettingsPageViewProps } from "./SettingsPageView";
import { FloatingCardSettings, FloatingCardShowSetting } from "./settings/FloatingCardSettings";
import { StartupPageSetting } from "./settings/StartupPageSetting";
import { DataDirectorySetting } from './settings/DataDirectorySetting';
import { SettingsDropdown } from "./settings/SettingsPresetDropdowns";

export type SettingsGeneralPanelProps = SettingsPageViewProps;

export function SettingsGeneralPanel(props: SettingsPageViewProps) {
  const {
    appAutoLaunchEnabled,
    autoInstall,
    autoInstallLoaded,
    autoInstallTouchedRef,
    closeBehavior,
    defaultTerminal,
    errorReportingEnabled,
    errorReportingSaving,
    externalNetworkEnabled,
    floatingCardAlwaysOnTop,
    floatingCardShowOnStartup,
    generalLoaded,
    generalLoadFailed,
    handleErrorReportingEnabledChange,
    hideDockIcon,
    isMacOS,
    language,
    languageOptions,
    loadGeneralConfig,
    loadUpdateSettings,
    menuBarQuotaEnabled,
    menuBarLeftClickOpensMainWindow,
    setMenuBarLeftClickOpensMainWindow,
    menuBarQuotaPlatform,
    menuBarQuotaPlatformOptions,
    openMenuBarQuotaModal,
    rememberMainWindowState,
    setAppAutoLaunchEnabled,
    setAutoInstall,
    setCloseBehavior,
    setDefaultTerminal,
    setExternalNetworkEnabled,
    setFloatingCardAlwaysOnTop,
    setFloatingCardShowOnStartup,
    setHideDockIcon,
    setShowTrayIcon,
    setLanguage,
    setMenuBarQuotaEnabled,
    setRememberMainWindowState,
    setStartupMinimized,
    setStartupPage,
    setTokenKeeperEnabled,
    setTrayIconStyle,
    setUpdateRemindersEnabled,
    setWebdavAllowedDomains,
    startupMinimized,
    startupPage,
    t,
    terminalOptions,
    tokenKeeperEnabled,
    trayIconStyle,
    showTrayIcon,
    updateRemindersEnabled,
    updateRemindersLoaded,
    updateRemindersTouchedRef,
    updateSettingsLoadFailed,
    webdavAllowedDomains,
  } = props;
  return (
    <>
    {(generalLoadFailed || updateSettingsLoadFailed) && (
      <div className="settings-load-error" role="alert">
        <AlertCircle size={16} />
        <span>{t('common.failed')}</span>
        <button
          type="button"
          className="btn btn-secondary"
          onClick={() => {
            if (generalLoadFailed) void loadGeneralConfig();
            if (updateSettingsLoadFailed) void loadUpdateSettings();
          }}
        >
          <RefreshCw size={14} />
          {t('common.refresh')}
        </button>
      </div>
    )}
    <SettingsAccountTransferSection directoryEntryOnly />
    <fieldset
      className="settings-general-fieldset"
      disabled={!generalLoaded}
      aria-busy={!generalLoaded}
    >
      <div className="group-title">{t('settings.general.commonTitle', '通用')}</div>
      <div className="settings-group">
        <div className="settings-row">
          <div className="row-label">
            <div className="row-title">{t('settings.general.language')}</div>
            <div className="row-desc">{t('settings.general.languageDesc')}</div>
          </div>
          <div className="row-control">
            <SettingsDropdown
              value={language}
              options={languageOptions.map((option) => ({
                value: option.value,
                label: option.label,
              }))}
              onChange={(nextValue) => setLanguage(normalizeLanguage(nextValue))}
              ariaLabel={t('settings.general.language')}
            />
          </div>
        </div>

        <div className="settings-row">
          <div className="row-label">
            <div className="row-title">{t('settings.general.defaultTerminal', '默认终端')}</div>
            <div className="row-desc">{t('settings.general.defaultTerminalDesc', 'CLI 打开时使用的终端')}</div>
          </div>
          <div className="row-control">
            <SettingsDropdown
              value={defaultTerminal}
              options={terminalOptions.map((option) => ({
                value: option.value,
                label: option.label,
              }))}
              onChange={setDefaultTerminal}
              ariaLabel={t('settings.general.defaultTerminal', '默认终端')}
            />
          </div>
        </div>

        <div className="settings-row">
          <div className="row-label">
            <div className="row-title">{t('settings.general.closeBehavior')}</div>
            <div className="row-desc">{t('settings.general.closeBehaviorDesc')}</div>
          </div>
          <div className="row-control">
            <SettingsDropdown
              value={closeBehavior}
              options={[
                { value: 'ask', label: t('settings.general.closeBehaviorAsk') },
                {
                  value: 'minimize',
                  label: t(showTrayIcon ? 'settings.general.closeBehaviorMinimize' : 'closeDialog.minimizeWindow'),
                },
                { value: 'quit', label: t('settings.general.closeBehaviorQuit') },
              ]}
              onChange={(nextValue) => setCloseBehavior(nextValue as 'ask' | 'minimize' | 'quit')}
              ariaLabel={t('settings.general.closeBehavior')}
            />
          </div>
        </div>

        <div className="settings-row">
          <div className="row-label">
            <div className="row-title">
              {t('settings.general.startupMinimized', '启动后自动最小化')}
            </div>
            <div className="row-desc">
              {t(
                'settings.general.startupMinimizedDesc',
                '应用启动完成后自动最小化主窗口，可从 Dock、任务栏或托盘恢复'
              )}
            </div>
          </div>
          <div className="row-control">
            <SettingsDropdown
              value={startupMinimized ? 'true' : 'false'}
              options={[
                { value: 'false', label: t('common.disable', '停用') },
                { value: 'true', label: t('common.enable', '启用') },
              ]}
              onChange={(nextValue) => setStartupMinimized(nextValue === 'true')}
              ariaLabel={t('settings.general.startupMinimized', '启动后自动最小化')}
            />
          </div>
        </div>

        <div className="settings-row">
          <div className="row-label">
            <div className="row-title">
              {t('settings.general.rememberMainWindowState', '记住主窗口位置和大小')}
            </div>
            <div className="row-desc">
              {t(
                'settings.general.rememberMainWindowStateDesc',
                '重启或从托盘重新打开时恢复主窗口位置和大小；默认关闭'
              )}
            </div>
          </div>
          <div className="row-control">
            <label className="switch">
              <input
                type="checkbox"
                checked={rememberMainWindowState}
                onChange={(event) => setRememberMainWindowState(event.target.checked)}
              />
              <span className="slider"></span>
            </label>
          </div>
        </div>

        <div className="settings-row">
          <div className="row-label">
            <div className="row-title">{t('settings.general.autoUpdate')}</div>
            <div className="row-desc">{t('settings.general.autoUpdateDesc')}</div>
          </div>
          <div className="row-control">
            <SettingsDropdown
              value={autoInstall ? 'true' : 'false'}
              disabled={!autoInstallLoaded}
              options={[
                { value: 'false', label: t('settings.general.autoUpdateOff') },
                { value: 'true', label: t('settings.general.autoUpdateOn') },
              ]}
              onChange={(nextValue) => {
                autoInstallTouchedRef.current = true;
                setAutoInstall(nextValue === 'true');
              }}
              ariaLabel={t('settings.general.autoUpdate')}
            />
          </div>
        </div>

        <div className="settings-row">
          <div className="row-label">
            <div className="row-title">{t('settings.general.updateReminder')}</div>
            <div className="row-desc">{t('settings.general.updateReminderDesc')}</div>
          </div>
          <div className="row-control">
            <SettingsDropdown
              value={updateRemindersEnabled ? 'true' : 'false'}
              disabled={!updateRemindersLoaded}
              options={[
                { value: 'true', label: t('settings.general.updateReminderOn') },
                { value: 'false', label: t('settings.general.updateReminderOff') },
              ]}
              onChange={(nextValue) => {
                updateRemindersTouchedRef.current = true;
                setUpdateRemindersEnabled(nextValue === 'true');
              }}
              ariaLabel={t('settings.general.updateReminder')}
            />
          </div>
        </div>

        <div className="settings-row">
          <div className="row-label">
            <div className="row-title">{t('settings.general.showTrayIcon')}</div>
            <div className="row-desc">{t('settings.general.showTrayIconDesc')}</div>
          </div>
          <div className="row-control">
            <label className="switch">
              <input
                type="checkbox"
                aria-label={t('settings.general.showTrayIcon')}
                checked={showTrayIcon}
                onChange={(event) => setShowTrayIcon(event.target.checked)}
              />
              <span className="slider"></span>
            </label>
          </div>
        </div>

        {isMacOS && (
          <>
            <div className="settings-row">
              <div className="row-label">
                <div className="row-title">
                  {t('settings.general.hideDockIcon', '是否隐藏Dock图标（仅 macOS）')}
                </div>
                <div className="row-desc">
                  {t(
                    'settings.general.hideDockIconDesc',
                    '独立控制程序坞图标显示状态，不受窗口最小化行为影响'
                  )}
                </div>
              </div>
              <div className="row-control">
                <SettingsDropdown
                  value={hideDockIcon ? 'true' : 'false'}
                  options={[
                    { value: 'false', label: t('settings.general.hideDockIconOff', '否（显示Dock图标）') },
                    { value: 'true', label: t('settings.general.hideDockIconOn', '是（隐藏Dock图标）') },
                  ]}
                  onChange={(nextValue) => setHideDockIcon(nextValue === 'true')}
                  ariaLabel={t('settings.general.hideDockIcon', '是否隐藏Dock图标（仅 macOS）')}
                />
              </div>
            </div>

            <div className="settings-row">
              <div className="row-label">
                <div className="row-title">
                  {t('settings.general.trayIconStyle', '菜单栏图标样式（仅 macOS）')}
                </div>
                <div className="row-desc">
                  {t(
                    'settings.general.trayIconStyleDesc',
                    '选择系统单色图标或原彩色 App 图标'
                  )}
                </div>
              </div>
              <div className="row-control">
                <SettingsDropdown
                  value={trayIconStyle}
                  disabled={!showTrayIcon}
                  options={[
                    { value: 'template', label: t('settings.general.trayIconStyleTemplate', '单色图标') },
                    { value: 'color', label: t('settings.general.trayIconStyleColor', '彩色图标') },
                  ]}
                  onChange={(nextValue) =>
                    setTrayIconStyle(nextValue === 'color' ? 'color' : 'template')
                  }
                  ariaLabel={t('settings.general.trayIconStyle', '菜单栏图标样式（仅 macOS）')}
                />
              </div>
            </div>

            <MenuBarLeftClickSetting
              opensMainWindow={menuBarLeftClickOpensMainWindow}
              disabled={!showTrayIcon}
              onChange={setMenuBarLeftClickOpensMainWindow}
            />

            <div className="settings-row">
              <div className="row-label">
                <div className="row-title">
                  {t('settings.general.menuBarQuota', '菜单栏显示实时额度')}
                </div>
                <div className="row-desc">
                  {showTrayIcon && menuBarQuotaEnabled
                    ? t(
                        'settings.general.menuBarQuotaEnabledDesc',
                        '已启用 · {{platform}} · 显示该平台当前账号的可用额度',
                        {
                          platform:
                            menuBarQuotaPlatformOptions.find(
                              (option) => option.value === menuBarQuotaPlatform
                            )?.label ?? menuBarQuotaPlatform,
                        }
                      )
                    : t(
                        'settings.general.menuBarQuotaDesc',
                        '启用后在菜单栏图标旁显示所选平台当前账号的剩余额度；平台等专属选项在弹框中配置'
                      )}
                </div>
              </div>
              <div className="row-control">
                <SettingsDropdown
                  value={showTrayIcon && menuBarQuotaEnabled ? 'true' : 'false'}
                  disabled={!showTrayIcon}
                  options={[
                    { value: 'false', label: t('common.disable', '停用') },
                    { value: 'true', label: t('common.enable', '启用') },
                  ]}
                  onChange={(nextValue) => {
                    if (nextValue === 'true') {
                      openMenuBarQuotaModal(menuBarQuotaEnabled ? 'edit' : 'enable');
                      return;
                    }
                    setMenuBarQuotaEnabled(false);
                  }}
                  ariaLabel={t('settings.general.menuBarQuota', '菜单栏显示实时额度')}
                />
                {showTrayIcon && menuBarQuotaEnabled ? (
                  <button
                    type="button"
                    className="btn btn-secondary"
                    onClick={() => openMenuBarQuotaModal('edit')}
                  >
                    {t('settings.general.menuBarQuotaConfigure', '配置')}
                  </button>
                ) : null}
              </div>
            </div>
          </>
        )}

        <FloatingCardSettings
          startup={floatingCardShowOnStartup} onTop={floatingCardAlwaysOnTop}
          onStartupChange={setFloatingCardShowOnStartup} onTopChange={setFloatingCardAlwaysOnTop}
        />

        <div className="settings-row">
          <div className="row-label">
            <div className="row-title">{t('settings.general.appAutoLaunch')}</div>
            <div className="row-desc">{t('settings.general.appAutoLaunchDesc')}</div>
          </div>
          <div className="row-control">
            <SettingsDropdown
              value={appAutoLaunchEnabled ? 'true' : 'false'}
              options={[
                { value: 'false', label: t('common.disable', '停用') },
                { value: 'true', label: t('common.enable', '启用') },
              ]}
              onChange={(nextValue) => setAppAutoLaunchEnabled(nextValue === 'true')}
              ariaLabel={t('settings.general.appAutoLaunch')}
            />
          </div>
        </div>

        <div className="settings-row">
          <div className="row-label">
            <div className="row-title">
              {t('settings.general.tokenKeeper', '后台授权保活')}
            </div>
            <div className="row-desc">
              {t(
                'settings.general.tokenKeeperDesc',
                '仅在授权快过期时分批刷新账号 Token，降低大量账号场景下的后台请求压力。',
              )}
            </div>
          </div>
          <div className="row-control">
            <label className="switch">
              <input
                type="checkbox"
                checked={tokenKeeperEnabled}
                onChange={(e) => setTokenKeeperEnabled(e.target.checked)}
              />
              <span className="slider"></span>
            </label>
          </div>
        </div>

        <div className="settings-row">
          <div className="row-label">
            <div className="row-title">
              {t('settings.general.errorReporting')}
            </div>
            <div className="row-desc">
              {t('settings.general.errorReportingDesc')}
            </div>
          </div>
          <div className="row-control">
            <label className="switch">
              <input
                type="checkbox"
                checked={errorReportingEnabled}
                disabled={errorReportingSaving}
                onChange={(e) => void handleErrorReportingEnabledChange(e.target.checked)}
              />
              <span className="slider"></span>
            </label>
          </div>
        </div>

        <FloatingCardShowSetting />

        <DataDirectorySetting />

        <StartupPageSetting value={startupPage} onChange={setStartupPage} />

        <div className="settings-row">
          <div className="row-label">
            <div className="row-title">
              {t('settings.general.externalNetwork', '允许外连')}
            </div>
            <div className="row-desc">
              {t(
                'settings.general.externalNetworkDesc',
                '关闭后阻断 WebDAV 同步与 OpenRouter 用量刷新（不影响应用更新等其他网络）'
              )}
            </div>
          </div>
          <div className="row-control">
            <label className="switch">
              <input
                type="checkbox"
                checked={externalNetworkEnabled}
                onChange={(e) => setExternalNetworkEnabled(e.target.checked)}
              />
              <span className="slider"></span>
            </label>
          </div>
        </div>

        <div className="settings-row">
          <div className="row-label">
            <div className="row-title">
              {t('settings.general.webdavAllowedDomains', 'WebDAV 域名白名单')}
            </div>
            <div className="row-desc">
              {t(
                'settings.general.webdavAllowedDomainsDesc',
                '逗号分隔；留空不限制。非空时同步 URL 主机必须匹配'
              )}
            </div>
          </div>
          <div className="row-control">
            <input
              className="settings-input"
              value={webdavAllowedDomains}
              onChange={(e) => setWebdavAllowedDomains(e.target.value)}
              placeholder="example.com, dav.example.org"
            />
          </div>
        </div>
      </div>
    </fieldset>
    </>
  );
}
