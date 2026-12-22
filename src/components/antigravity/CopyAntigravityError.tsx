import { useState } from 'react';
import { Check, Copy } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { antigravityErrorText } from '../../utils/antigravityRecovery';

export function CopyAntigravityError({ message }: { message?: string | null }) {
  const { t } = useTranslation();
  const [copied, setCopied] = useState('');
  const [failed, setFailed] = useState(false);
  const text = antigravityErrorText(message);
  if (!text) return null;
  return <button type="button" className="btn btn-secondary btn-sm" onClick={async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(text);
      setFailed(false);
    } catch {
      setCopied('');
      setFailed(true);
    }
  }}>
    {copied === text ? <Check size={14} /> : <Copy size={14} />}
    {failed ? t('common.shared.export.copyFailed') : copied === text ? t('common.copied', '已复制') : t('common.shared.oauth.copyError', '复制错误信息')}
  </button>;
}
