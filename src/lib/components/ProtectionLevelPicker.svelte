<script lang="ts">
  // One click picks how walled off this instance runs: like Settings, normal,
  // protected, or protected with no internet. Lowering it asks first.
  import { t } from '$lib/i18n.svelte';
  import { Settings2, Shield, ShieldCheck, WifiOff } from '@lucide/svelte';
  import ProtectionOffConfirm from './ProtectionOffConfirm.svelte';
  import { protectionLevel, type ProtectionLevel } from '$lib/protection';
  import type { Instance, Settings } from '$lib/types';

  let {
    protection = $bindable(),
    network = $bindable(),
    settings,
    settingsWhy,
    name
  }: {
    protection: Instance['protection'];
    network: Instance['protectionNetwork'];
    settings: Settings;
    /** What Settings alone decides for this instance (a reason, or null). */
    settingsWhy: string | null;
    name: string;
  } = $props();

  type Choice = 'settings' | ProtectionLevel;
  const choice = $derived<Choice>(
    protection == null ? 'settings' : protection === 'off' ? 'normal' : (network ?? settings.protectionNetwork) ? 'protected' : 'offline'
  );
  const now = $derived(protectionLevel({ protection, protectionNetwork: network }, settings, settingsWhy));
  const fromSettings = $derived(protectionLevel({ protection: null, protectionNetwork: null }, settings, settingsWhy));

  const levelName = (l: ProtectionLevel) => (l === 'normal' ? t('Normal') : l === 'protected' ? t('Protected') : t('Protected, offline'));

  const choices = $derived([
    { id: 'settings' as const, icon: Settings2, title: t('Like Settings'), line: t('Right now: {level}', { level: levelName(fromSettings).toLowerCase() }) },
    { id: 'normal' as const, icon: Shield, title: t('Normal'), line: t('Mods can reach anything you can') },
    { id: 'protected' as const, icon: ShieldCheck, title: t('Protected'), line: t('Its own folder only; servers work') },
    { id: 'offline' as const, icon: WifiOff, title: t('Protected, offline'), line: t('Its own folder only; no internet') }
  ]);

  function apply(c: Choice) {
    if (c === 'settings') [protection, network] = [null, null];
    else if (c === 'normal') [protection, network] = ['off', null];
    else [protection, network] = ['on', c === 'protected'];
  }

  let pending = $state<Choice | null>(null);
  function pick(c: Choice) {
    if (c === choice) return;
    const after = c === 'settings' ? fromSettings : c;
    // Walls coming down: make sure it's the player's own idea.
    if (now !== 'normal' && after === 'normal') pending = c;
    else apply(c);
  }
</script>

<div class="levels" role="radiogroup" aria-label={t('How this instance runs')}>
  {#each choices as c (c.id)}
    <button
      class="level"
      class:on={choice === c.id}
      class:safe={c.id === 'protected' || c.id === 'offline' || (c.id === 'settings' && fromSettings !== 'normal')}
      role="radio"
      aria-checked={choice === c.id}
      onclick={() => pick(c.id)}
    >
      <c.icon size={18} />
      <b>{c.title}</b>
      <span>{c.line}</span>
    </button>
  {/each}
</div>

{#if pending}
  <ProtectionOffConfirm
    {name}
    onconfirm={() => {
      if (pending) apply(pending);
      pending = null;
    }}
    oncancel={() => (pending = null)}
  />
{/if}

<style>
  .levels {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 8px;
    margin: 4px 0 6px;
  }
  @media (max-width: 900px) {
    .levels {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
  .level {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 3px;
    padding: 11px 12px;
    border-radius: 11px;
    border: 1px solid var(--border);
    background: rgba(255, 255, 255, 0.03);
    color: var(--text);
    text-align: left;
    cursor: pointer;
    transition:
      border-color 0.15s,
      background 0.15s;
  }
  .level:hover {
    background: rgba(255, 255, 255, 0.06);
  }
  .level :global(svg) {
    color: var(--muted);
    margin-bottom: 3px;
  }
  .level b {
    font-size: 13px;
  }
  .level span {
    font-size: 11.5px;
    line-height: 1.35;
    color: var(--muted);
  }
  .level.on {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }
  .level.on :global(svg) {
    color: var(--accent);
  }
  .level.on.safe :global(svg) {
    color: #34d399;
  }
</style>
