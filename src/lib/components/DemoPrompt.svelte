<script lang="ts">
  import { t } from '$lib/i18n.svelte';
  import { Download } from '@lucide/svelte';
  import Modal from './Modal.svelte';
  import { demo, type DemoReason } from '$lib/demo.svelte';

  const DOWNLOAD = 'https://www.peaklauncher.com/download/';

  const copy: Record<DemoReason, [string, string]> = {
    play: ['Download Peak to play', 'This is a demo running in your browser, so it can’t start Minecraft. Peak is free and takes about a minute to install.'],
    install: ['Download Peak to install this', 'This is a demo running in your browser, so nothing gets downloaded. In Peak, this installs everything for you, Java included.'],
    account: ['Download Peak to sign in', 'This is a demo running in your browser. Peak signs in with your Microsoft account, the same one Minecraft uses.'],
    files: ['That needs the real app', 'This is a demo running in your browser, so it can’t touch files on your computer.'],
    change: ['Changes are off in the demo', 'This is a demo with made-up data, so it stays as it is. In Peak, everything here is yours to change.']
  };

  let last = $state<DemoReason>('play');
  $effect.pre(() => {
    if (demo.reason) last = demo.reason;
  });
  const close = () => (demo.reason = null);
</script>

<a class="badge" href={DOWNLOAD} target="_top">{t('Demo')} · {t('made-up data')}</a>

{#if demo.reason}
  <Modal title={t(copy[last][0])} width={440} onclose={close}>
    <p class="lede">{t(copy[last][1])}</p>
    <div class="actions">
      <button class="btn ghost" onclick={close}>{t('Keep looking around')}</button>
      <a class="btn primary" href={DOWNLOAD} target="_top" onclick={close}><Download size={15} /> {t('Download Peak')}</a>
    </div>
  </Modal>
{/if}

<style>
  .badge {
    position: fixed;
    left: 12px;
    bottom: 12px;
    z-index: 150;
    padding: 4px 10px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.02em;
    color: var(--muted);
    background: rgba(15, 18, 28, 0.72);
    border: 1px solid rgba(255, 255, 255, 0.12);
    text-decoration: none;
    backdrop-filter: blur(6px);
  }
  .badge:hover {
    color: #fff;
  }
  .lede {
    margin: 0 0 18px;
    line-height: 1.55;
    color: var(--muted);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .actions a {
    text-decoration: none;
  }
</style>
