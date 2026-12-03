<script lang="ts">
  // Asked before protected play is switched off, since "turn it off to make
  // the mod work" is a common way to trick players. The button waits a few
  // seconds so it can't be clicked through without reading.
  import { t } from '$lib/i18n.svelte';
  import { onMount } from 'svelte';
  import { ShieldOff, TriangleAlert } from '@lucide/svelte';
  import Modal from './Modal.svelte';

  let { name = '', onconfirm, oncancel }: { name?: string; onconfirm: () => void; oncancel: () => void } = $props();

  let wait = $state(5);
  onMount(() => {
    const timer = setInterval(() => {
      wait -= 1;
      if (wait <= 0) clearInterval(timer);
    }, 1000);
    return () => clearInterval(timer);
  });
</script>

<Modal title={name ? t('Turn off protection for {name}?', { name }) : t('Turn off protected play?')} width={460} onclose={oncancel}>
  <p class="what">
    {t('Without it, mods get the same access to this computer as you: your files, your browser\'s saved logins, Discord, and the accounts saved in Peak.')}
  </p>
  <div class="told">
    <TriangleAlert size={18} />
    <div>
      <b>{t('Did someone tell you to do this?')}</b>
      <p>
        {t('"It only works with protection off" is a common trick to get a harmful mod onto your computer. A mod you can trust rarely needs it. If a mod needs a certain folder, add that folder instead.')}
      </p>
    </div>
  </div>
  <div class="actions">
    <button class="btn danger" disabled={wait > 0} onclick={onconfirm}>
      <ShieldOff size={15} />
      {wait > 0 ? t('Turn off ({n})', { n: wait }) : t('Turn off')}
    </button>
    <button class="btn primary" onclick={oncancel}>{t('Keep it on')}</button>
  </div>
</Modal>

<style>
  .what {
    margin: 0 0 12px;
    font-size: 13px;
    line-height: 1.55;
    color: var(--muted);
  }
  .told {
    display: flex;
    gap: 10px;
    padding: 11px 13px;
    border-radius: 10px;
    background: rgba(240, 170, 60, 0.09);
    border: 1px solid rgba(240, 170, 60, 0.35);
    font-size: 13px;
    line-height: 1.5;
  }
  .told :global(svg) {
    flex-shrink: 0;
    margin-top: 2px;
    color: #f0aa3c;
  }
  .told p {
    margin: 4px 0 0;
    color: var(--muted);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 16px;
  }
  .actions :global(svg) {
    vertical-align: -3px;
  }
</style>
