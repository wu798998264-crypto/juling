import { useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { CircleHelp, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { Page } from '../../types/navigation';
import { PLATFORM_PAGE_MAP } from '../../types/platform';
import { getPlatformLabel } from '../../utils/platformMeta';
import { autoEnabled, enterGuide, guidePlatforms, nextStep, requestGuide, setAutoEnabled, type Step } from './model';
import { placeGuide } from './placement';
import './guide.css';

export function AccountGuidePreferences({ onNavigate }: { onNavigate: (page: Page) => void }) {
  const { t } = useTranslation();
  const [auto, setAuto] = useState(autoEnabled);
  return (
    <div className="juling-guide-settings">
      <label><input type="checkbox" checked={auto} onChange={event => {
        setAutoEnabled(event.target.checked);
        setAuto(event.target.checked);
      }} />{t('accountGuide.auto')}</label>
      <select value="" aria-label={t('accountGuide.repeat')} onChange={event => {
        const key = event.target.value;
        if (key === 'claude_cli') {
          requestGuide(key);
          onNavigate('claude-cli');
          return;
        }
        const platform = guidePlatforms.find(item => item === key);
        if (!platform) return;
        requestGuide(platform);
        onNavigate(PLATFORM_PAGE_MAP[platform]);
      }}>
        <option value="" disabled>{t('accountGuide.title')} · {t('accountGuide.repeat')}</option>
        {guidePlatforms.map(id => <option key={id} value={id}>{getPlatformLabel(id, t)}</option>)}
        <option value="claude_cli">Claude CLI</option>
      </select>
    </div>
  );
}

export function AccountGuide({ platform, open, suspended = false }: {
  platform: string;
  open: boolean;
  suspended?: boolean;
}) {
  const { t } = useTranslation();
  const button = useRef<HTMLButtonElement>(null);
  const popover = useRef<HTMLDivElement>(null);
  const [step, setStep] = useState<Step>('idle');
  const [active, setActive] = useState(false);
  const [missing, setMissing] = useState(false);
  const showBubble = active && step !== 'idle' && !suspended;

  useLayoutEffect(() => {
    // A cached Codex page may be mounted invisibly by the API service.
    const host = button.current?.closest<HTMLElement>('.app-page-keep-alive');
    const sync = () => setActive(!host?.hidden);
    sync();
    if (!host) return;
    const observer = new MutationObserver(sync);
    observer.observe(host, { attributes: true, attributeFilter: ['hidden'] });
    return () => observer.disconnect();
  }, []);

  useLayoutEffect(() => {
    if (!active) { setStep('idle'); return; }
    if (!open) {
      const initial = enterGuide(platform, false);
      if (initial !== 'idle') setStep(initial);
    }
    setStep(previous => nextStep(previous, open));
  }, [active, open, platform]);

  useLayoutEffect(() => {
    const trigger = button.current;
    const bubble = popover.current;
    if (!trigger || !bubble || !showBubble) return;
    const scope = trigger.closest('main, .main-content, .app-page-keep-alive') ?? document;
    const visible = (root: ParentNode, selector: string) =>
      Array.from(root.querySelectorAll<HTMLElement>(selector)).find(n => n.getClientRects().length);
    const target = step === 'method'
      ? visible(document, '.platform-account-add-modal .modal-tabs, .codex-account-add-modal .modal-tabs, .platform-account-add-modal .modal-header, .codex-account-add-modal .modal-header')
      : step === 'use' ? visible(scope, '[data-juling-account-action]')
      : trigger.previousElementSibling as HTMLElement | null;
    setMissing(!target);
    const anchor = target ?? trigger;
    const position = () => {
      const rect = anchor.getBoundingClientRect();
      const pos = placeGuide(rect, bubble.offsetWidth, bubble.scrollHeight, innerWidth, innerHeight);
      Object.assign(bubble.style, { top: pos.top + 'px', left: pos.left + 'px', maxHeight: pos.maxHeight + 'px' });
    };
    const close = () => setStep('idle');
    const handleEscape = (e: KeyboardEvent) => { if (e.key === 'Escape') close(); };
    anchor.classList.add('juling-guide-highlight');
    if (step === 'use') anchor.addEventListener('click', close);
    position();
    const resize = new ResizeObserver(position);
    resize.observe(anchor);
    resize.observe(bubble);
    window.addEventListener('scroll', position, true);
    window.addEventListener('resize', position);
    window.addEventListener('keydown', handleEscape);
    return () => {
      anchor.classList.remove('juling-guide-highlight');
      anchor.removeEventListener('click', close);
      resize.disconnect();
      window.removeEventListener('scroll', position, true);
      window.removeEventListener('resize', position);
      window.removeEventListener('keydown', handleEscape);
    };
  }, [step, platform, open, showBubble]);

  const title = t('accountGuide.title');
  const number = step === 'add' ? 1 : step === 'method' ? 2 : 3;
  return <>
    <button type="button" ref={button} aria-label={title} title={title} aria-expanded={showBubble}
      className="btn btn-secondary icon-only" onClick={() => setStep(step === 'idle' ? 'add' : 'idle')}>
      <CircleHelp size={15} />
    </button>
    {showBubble && createPortal(
      <div className="juling-guide-bubble" role="region" aria-live="polite" aria-label={title} ref={popover}>
        <header><span>{number} / 3</span><strong>{t('accountGuide.' + step)}</strong>
          <button type="button" aria-label={t('accountGuide.skip')} onClick={() => setStep('idle')}><X size={15} /></button>
        </header>
        <p>{step === 'add' ? t('accountGuide.addHint') : step === 'method' ? t('accountGuide.login')
          : t(missing ? 'accountGuide.hidden' : 'accountGuide.action')}</p>
        <footer>
          {step === 'add' && <button type="button" onClick={() => setStep('use')}>{t('accountGuide.showAction')}</button>}
          <button type="button" onClick={() => setStep('idle')}>{t(step === 'use' ? 'accountGuide.finish' : 'accountGuide.skip')}</button>
        </footer>
      </div>, document.body)}
  </>;
}
