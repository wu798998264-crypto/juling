import { useEffect, useMemo, useState } from 'react';
import { Crosshair } from 'lucide-react';
import { PlatformOverviewTabsHeader, PlatformOverviewTab } from '../components/platform/PlatformOverviewTabsHeader';
import { CodebuddyCnInstancesContent } from './CodebuddyCnInstancesPage';
import { useCodebuddyCnAccountStore } from '../stores/useCodebuddyCnAccountStore';
import * as codebuddyCnService from '../services/codebuddyCnService';
import {
  CodebuddyAccount,
  type CodebuddyOfficialQuotaResource,
  getCodebuddyAccountDisplayEmail,
  getCodebuddyOfficialQuotaModel,
  getCodebuddyPlanBadge,
  getCodebuddyTierBadgeClass,
  getCodebuddyUsage,
  getCodebuddyQuotaCategoryGroups,
} from '../types/codebuddy';
import { useProviderAccountsPage } from '../hooks/useProviderAccountsPage';
import { useWorkbuddyProbeAutoRecheck } from '../hooks/useWorkbuddyProbeAutoRecheck';
import { CodebuddySuiteAccountsSharedView, type CodebuddySuiteAccountsPlatformConfig } from '../components/codebuddy-suite/CodebuddySuiteAccountsSharedView';
import { CodebuddyQuotaCreditsSummary } from '../components/codebuddy-suite/CodebuddyQuotaCreditsSummary';
import { CodebuddyLaunchDialog } from '../components/codebuddy/CodebuddyLaunchDialog';
import { CodebuddySessionManager } from '../components/codebuddy/CodebuddySessionManager';
import { emitCurrentAccountChanged } from '../utils/accountSyncEvents';
import { compareCurrentAccountFirst } from '../utils/currentAccountSort';
import { WorkbuddyModelProbeModal } from '../components/workbuddy/WorkbuddyModelProbeModal';
import { WorkbuddyProbeNotice } from '../components/workbuddy/WorkbuddyProbeNotice';
import { subscribeWorkbuddyProbeStatus } from '../utils/workbuddyProbeStatus';

const CB_FLOW_NOTICE_COLLAPSED_KEY = 'agtools.codebuddycn.flow_notice_collapsed';

function compareQuotaItems(a: CodebuddyOfficialQuotaResource, b: CodebuddyOfficialQuotaResource): number {
  const aAvailable = !!a.unlimited || a.remain > 0;
  const bAvailable = !!b.unlimited || b.remain > 0;
  if (aAvailable !== bAvailable) return aAvailable ? -1 : 1;

  const aExpires = a.expireAt ?? Number.POSITIVE_INFINITY;
  const bExpires = b.expireAt ?? Number.POSITIVE_INFINITY;
  if (aExpires !== bExpires) return aExpires - bExpires;

  return b.remain - a.remain;
}

const codebuddyCnPlatformConfig: CodebuddySuiteAccountsPlatformConfig<CodebuddyAccount> = {
  pageClassName: 'codebuddy-accounts-page',
  quickSettingsType: 'codebuddy_cn',
  searchPlaceholderKey: 'codebuddyCn.search',
  searchPlaceholderDefault: '搜索 CodeBuddy CN 账号...',
  flowNotice: {
    titleKey: 'codebuddyCn.flowNotice.title',
    titleDefault: 'CodeBuddy CN · 本机接入边界',
    descKey: 'codebuddyCn.flowNotice.desc',
    descDefault: '切号只在你的电脑内完成：聚灵读取 CodeBuddy CN 登录会话，经系统凭据服务解密后写回同一位置。',
    permissionKey: 'codebuddyCn.flowNotice.permission',
    permissionDefault: '本机动作：访问 state.vscdb，并使用 macOS Keychain、Windows DPAPI 或 Linux Secret Service 处理登录会话。',
    networkKey: 'codebuddyCn.flowNotice.network',
    networkDefault: '外部通信：仅 OAuth、Token 刷新和额度查询连接 CodeBuddy CN 官方服务；本地数据库、系统密钥与凭据原文不会上传。',
  },
  noAccountsKey: 'codebuddyCn.noAccounts',
  noAccountsDefault: '暂无 CodeBuddy CN 账号',
  addAccountTitleKey: 'codebuddyCn.addAccount',
  addAccountTitleDefault: '添加 CodeBuddy CN 账号',
  oauthDescKey: 'codebuddyCn.oauthDesc',
  oauthDescDefault: '点击下方按钮将在浏览器中打开 CodeBuddy CN 授权页面。',
  oauthFeatureCardClassName: 'codebuddy-oauth-feature-card',
  oauthFeatureTitleKey: 'codebuddy.oauthFeature.oauth.title',
  oauthFeatureTitleDefault: '仅授权 IDE 登录信息',
  oauthFeatureItem1Key: 'codebuddy.oauthFeature.oauth.item1',
  oauthFeatureItem1Default: '在浏览器完成 OAuth 后即可添加账号并用于 IDE 切换。',
  oauthFeatureItem2Key: 'codebuddy.oauthFeature.oauth.item2',
  oauthFeatureItem2Default: '授权完成后会自动刷新资源包配额数据。',
  oauthFeatureItem3Key: 'codebuddy.oauthFeature.oauth.item3',
  oauthFeatureItem3Default: '账号卡片将按资源包展示额度、进度和刷新/到期时间。',
  oauthUrlInputPlaceholderKey: 'codebuddy.oauthUrlInputPlaceholder',
  oauthUrlInputPlaceholderDefault: '可手动输入授权地址',
  oauthWaitingKey: 'codebuddy.oauthWaiting',
  oauthWaitingDefault: '等待授权完成...',
  tokenDescKey: 'codebuddyCn.tokenDesc',
  tokenDescDefault: '粘贴 CodeBuddy CN 的 access token：',
  importLocalDescKey: 'codebuddyCn.import.localDesc',
  importLocalDescDefault: '支持从本机 CodeBuddy CN 客户端或 JSON 文件导入账号数据。',
  importLocalClientKey: 'codebuddyCn.import.localClient',
  importLocalClientDefault: '从本机 CodeBuddy CN 导入',
  syncButtonTitle: (t) => t('codebuddyCn.syncToWorkbuddy', '同步到 WorkBuddy'),
  syncSuccessMessage: (t, count) => t('codebuddyCn.syncSuccess', '成功同步 {{count}} 个账号到 WorkBuddy', { count }),
  syncFailedMessage: (t, error) => t('codebuddyCn.syncFailed', '同步失败: {{error}}', { error }),
  runSync: () => codebuddyCnService.syncCodebuddyCnToWorkbuddy(),
  getDisplayEmail: (account) => getCodebuddyAccountDisplayEmail(account),
  getPlanBadge: (account) => getCodebuddyPlanBadge(account),
  getPlanBadgeClass: getCodebuddyTierBadgeClass,
  getUsage: (account) => getCodebuddyUsage(account),
  getQuotaGroups: (account, t) => getCodebuddyQuotaCategoryGroups(account, t).map((group) => ({
    ...group,
    items: [...group.items].sort(compareQuotaItems),
  })),
  hasQuotaData: (account) => {
    const model = getCodebuddyOfficialQuotaModel(account);
    return model.resources.length > 0 || model.extra.total > 0 || model.extra.remain > 0 || model.extra.used > 0;
  },
  usagePrefix: 'codebuddy',
  quotaPrefix: 'codebuddy',
  tableUsageClassName: 'codebuddy-table-usage',
};

export function CodebuddyCnAccountsPage() {
  const [activeTab, setActiveTab] = useState<PlatformOverviewTab>('overview');
  const [selectedAccountIds, setSelectedAccountIds] = useState<string[]>([]);
  const [probeOpen, setProbeOpen] = useState(false);
  const [probeAccountId, setProbeAccountId] = useState<string | null>(null);
  const [probeVersion, setProbeVersion] = useState(0);
  const [launchAccountId, setLaunchAccountId] = useState<string | null>(null);
  const store = useCodebuddyCnAccountStore();

  // 探测结果变化时刷新卡片上的受限标识
  useEffect(() => subscribeWorkbuddyProbeStatus(() => setProbeVersion((v) => v + 1)), []);

  // 恢复时间过后自动复测：确认恢复则在卡片提示后标注「已恢复」（CN 与 WorkBuddy 额度共享、同一套逻辑）
  useWorkbuddyProbeAutoRecheck(store.accounts, 'codebuddy_cn');

  const page = useProviderAccountsPage<CodebuddyAccount>({
    platformKey: 'CodeBuddy CN',
    oauthLogPrefix: 'CodebuddyCnOAuth',
    flowNoticeCollapsedKey: CB_FLOW_NOTICE_COLLAPSED_KEY,
    exportFilePrefix: 'codebuddy_cn_accounts',
    oauthTabKeys: ['oauth'],
    store: {
      accounts: store.accounts,
      currentAccountId: store.currentAccountId,
      loading: store.loading,
      error: store.error,
      fetchAccounts: store.fetchAccounts,
      fetchCurrentAccountId: store.fetchCurrentAccountId,
      deleteAccounts: store.deleteAccounts,
      refreshToken: store.refreshToken,
      refreshAllTokens: store.refreshAllTokens,
      setCurrentAccountId: store.setCurrentAccountId,
      updateAccountTags: store.updateAccountTags,
    },
    oauthService: {
      startLogin: codebuddyCnService.startCodebuddyCnOAuthLogin,
      completeLogin: codebuddyCnService.completeCodebuddyCnOAuthLogin,
      cancelLogin: codebuddyCnService.cancelCodebuddyCnOAuthLogin,
    },
    dataService: {
      importFromJson: codebuddyCnService.importCodebuddyCnFromJson,
      addWithToken: codebuddyCnService.addCodebuddyCnAccountWithToken,
      exportAccounts: codebuddyCnService.exportCodebuddyCnAccounts,
      injectToVSCode: codebuddyCnService.injectCodebuddyCnToVSCode,
    },
    getDisplayEmail: (account) => getCodebuddyAccountDisplayEmail(account),
  });

  const launchAccount = store.accounts.find((account) => account.id === launchAccountId);
  const launchPlan = launchAccount ? getCodebuddyPlanBadge(launchAccount) : '';

  async function launchDesktop(accountId: string) {
    try {
      await codebuddyCnService.injectCodebuddyCnToVSCode(accountId, true, true);
      store.setCurrentAccountId(accountId);
      void emitCurrentAccountChanged({ platformId: 'codebuddy_cn', accountId, reason: 'switch' });
    } finally {
      void store.fetchAccounts();
    }
  }

  const accountsForInstances = useMemo(
    () =>
      [...store.accounts].sort((a, b) => {
        const currentFirstDiff = compareCurrentAccountFirst(a.id, b.id, store.currentAccountId);
        if (currentFirstDiff !== 0) {
          return currentFirstDiff;
        }
        const diff = b.created_at - a.created_at;
        return page.sortDirection === 'desc' ? diff : -diff;
      }),
    [page.sortDirection, store.accounts, store.currentAccountId],
  );

  const platformConfig = useMemo<
    CodebuddySuiteAccountsPlatformConfig<CodebuddyAccount>
  >(
    () => ({
      ...codebuddyCnPlatformConfig,
      // 与 WorkBuddy 一致：用「总剩余额度 + 分组明细」的新版概览替换平铺资源包列表
      renderQuotaSummary: (account) => {
        const groups = getCodebuddyQuotaCategoryGroups(
          account,
          page.t as (key: string, defaultValue?: string) => string,
        );
        return groups.some((group) => group.visible) ? (
          <CodebuddyQuotaCreditsSummary groups={groups} />
        ) : null;
      },
      renderCardActionExtra: (account) => (
        <button
          type="button"
          className="card-action-btn"
          onClick={() => {
            setProbeAccountId(account.id);
            setProbeOpen(true);
          }}
          title={page.t('workbuddy.modelProbe.title', '探测模型')}
        >
          <Crosshair size={14} />
        </button>
      ),
      renderCardNotice: (account) => <WorkbuddyProbeNotice accountId={account.id} />,
    }),
    [page.t, probeVersion],
  );

  return (
    <div className={`ghcp-accounts-page ${codebuddyCnPlatformConfig.pageClassName}`}>
      {activeTab === 'overview' && (
        <div className="page-toolbar workbuddy-probe-toolbar">
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={() => {
              setProbeAccountId(null);
              setProbeOpen(true);
            }}
          >
            <Crosshair size={14} aria-hidden="true" />
            {page.t('workbuddy.modelProbe.open', '批量探测模型')}
          </button>
        </div>
      )}
      <PlatformOverviewTabsHeader
        platform="codebuddy_cn"
        active={activeTab}
        onTabChange={setActiveTab}
        tabs={['overview', 'sessions', 'instances']}
      />
      {activeTab === 'instances' ? (
        <CodebuddyCnInstancesContent accountsForSelect={accountsForInstances} />
      ) : activeTab === 'sessions' ? (
        <CodebuddySessionManager platform="cn" accounts={store.accounts as any} />
      ) : (
        <CodebuddySuiteAccountsSharedView
          accounts={store.accounts}
          loading={store.loading}
          page={page}
          platformConfig={platformConfig}
          onSelectionChange={setSelectedAccountIds}
          onLaunchAccount={(account) => setLaunchAccountId(account.id)}
          onRefreshAccounts={() => { store.fetchAccounts(); }}
        />
      )}
      {probeOpen && (
        <WorkbuddyModelProbeModal
          platform="codebuddy_cn"
          accounts={store.accounts}
          currentAccountId={probeAccountId ?? store.currentAccountId}
          selectedAccountIds={selectedAccountIds}
          initialScope={probeAccountId ? 'current' : undefined}
          lockedAccountId={probeAccountId}
          onClose={() => {
            setProbeOpen(false);
            setProbeAccountId(null);
          }}
        />
      )}
      {launchAccount && (
        <CodebuddyLaunchDialog
          key={launchAccount.id}
          account={{ region: 'china', accountId: launchAccount.id }}
          accountLabel={page.maskAccountText(getCodebuddyAccountDisplayEmail(launchAccount))}
          plan={launchPlan}
          planClass={getCodebuddyTierBadgeClass(launchPlan)}
          onLaunchDesktop={() => launchDesktop(launchAccount.id)}
          onClose={() => setLaunchAccountId(null)}
        />
      )}
    </div>
  );
}
