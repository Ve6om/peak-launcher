<script lang="ts">
  // How the last protected session went: whether the game stayed inside its
  // own folder, or which folders it reached for and was kept out of. Those
  // can be allowed here, one at a time, just for this instance.
  import { t } from '$lib/i18n.svelte';
  import { ShieldCheck, FolderOpen, X, WifiOff } from '@lucide/svelte';
  import { api } from '$lib/api';
  import { app, refreshInstances, toast, errorText, ago } from '$lib/state.svelte';
  import { shownPath } from '$lib/privacy.svelte';
  import type { Instance, ProtectionReport } from '$lib/types';

  let { inst }: { inst: Instance } = $props();

  let report = $state<ProtectionReport | null>(null);
  $effect(() => {
    const id = inst.id;
    void app.reportTick[id];
    api.protectionReport(id).then((r) => (report = r)).catch(() => (report = null));
  });

  // Folders the player chose to ignore stay ignored (kept on this computer).
  const ignoreKey = $derived(`peak.protection.ignored.${inst.id}`);
  let ignored = $state<string[]>([]);
  $effect(() => {
    try {
      ignored = JSON.parse(localStorage.getItem(ignoreKey) ?? '[]');
    } catch {
      ignored = [];
    }
  });

  const same = (a: string, b: string) => a.replace(/\\/g, '/').toLowerCase() === b.replace(/\\/g, '/').toLowerCase();
  // This session's finds first, then the last report's, minus anything allowed or ignored.
  const offers = $derived(
    [...(app.refused[inst.id] ?? []), ...(report?.refused ?? [])].filter(
      (p, i, all) =>
        all.findIndex((q) => same(p, q)) === i &&
        !ignored.some((q) => same(p, q)) &&
        !(inst.protectionFolders ?? []).some((f) => same(f.path, p)) &&
        !(app.settings?.protectionFolders ?? []).some((f) => same(f.path, p))
    )
  );

  function ignore(path: string) {
    ignored = [...ignored, path];
    localStorage.setItem(ignoreKey, JSON.stringify(ignored));
  }

  async function allow(path: string, write: boolean) {
    try {
      const folders = [...(inst.protectionFolders ?? []).filter((f) => !same(f.path, path)), { path, write }];
      await api.updateInstance({ ...inst, protectionFolders: folders });
      await refreshInstances();
      toast(t('Allowed. It takes effect the next time you play.'), 'success');
    } catch (e) {
      toast(errorText(e), 'error');
    }
  }

  const minutes = (m: number) => (m < 60 ? t('{n} min', { n: Math.max(1, m) }) : t('{h} h {m} min', { h: Math.floor(m / 60), m: m % 60 }));
</script>

{#if offers.length || report}
  <section class="report glass" class:clean={!offers.length}>
    <div class="head">
      <ShieldCheck size={18} />
      <div class="text">
        {#if offers.length}
          <b>{offers.length === 1 ? t('Protected play kept this game out of a folder') : t('Protected play kept this game out of {n} folders', { n: offers.length })}</b>
          <p>{t('If a mod needs it (to save schematics or recordings, say), let this instance use it. Only allow folders you expected.')}</p>
        {:else if report?.refused.length}
          <b>{report.refused.length === 1 ? t('Last protected session: kept out of a folder, which you\'ve since sorted') : t('Last protected session: kept out of {n} folders, which you\'ve since sorted', { n: report.refused.length })}</b>
        {:else}
          <b>{t('Last protected session: it stayed inside its own folder')}</b>
        {/if}
      </div>
      {#if report}
        <span class="when">
          {#if report.offline}<WifiOff size={12} />{/if}
          {ago(report.ended)} · {minutes(report.minutes)}
        </span>
      {/if}
    </div>
    {#if offers.length}
      <ul>
        {#each offers as path (path)}
          <li>
            <FolderOpen size={15} />
            <span class="path mono" title={shownPath(path)}>{shownPath(path)}</span>
            <button class="btn" onclick={() => allow(path, false)}>{t('Let it open files')}</button>
            <button class="btn" onclick={() => allow(path, true)}>{t('Let it change files')}</button>
            <button class="btn ghost icon" aria-label={t('Ignore')} title={t('Ignore')} onclick={() => ignore(path)}><X size={14} /></button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}

<style>
  .report {
    padding: 14px 16px;
    border: 1px solid rgba(52, 211, 153, 0.3);
  }
  .report.clean {
    padding: 10px 16px;
  }
  .head {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }
  .clean .head {
    align-items: center;
  }
  .head > :global(svg) {
    flex-shrink: 0;
    margin-top: 1px;
    color: #34d399;
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  .head b {
    font-size: 13.5px;
  }
  .head p {
    margin: 3px 0 0;
    font-size: 12.5px;
    color: var(--muted);
  }
  .when {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
    font-size: 12px;
    color: var(--muted);
  }
  ul {
    list-style: none;
    margin: 10px 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  li > :global(svg) {
    color: var(--muted);
    flex-shrink: 0;
  }
  li .btn {
    padding: 5px 10px;
    font-size: 12px;
  }
  li .btn.icon {
    width: 28px;
    padding: 0;
  }
  .path {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12.5px;
  }
</style>
