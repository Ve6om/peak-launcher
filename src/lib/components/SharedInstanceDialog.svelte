<script lang="ts">
  import { t } from '$lib/i18n.svelte';
  // A friend shared an instance: everything that would be installed, looked
  // up on Modrinth by this Peak (not taken from the friend), and an Install
  // button only after the player has seen it.
  import { ShieldCheck, TriangleAlert, Package, Download, SlidersHorizontal, Globe } from '@lucide/svelte';
  import Modal from './Modal.svelte';
  import ProjectIcon from './ProjectIcon.svelte';
  import { api } from '$lib/api';
  import { go, toast, errorText, refreshInstances } from '$lib/state.svelte';
  import { sharedOpen, inviteDetails, answerInvite } from '$lib/social.svelte';
  import type { ShareManifest, SharePreview } from '$lib/types';

  const inv = $derived(sharedOpen.invite!);
  let manifest = $state<ShareManifest | null>(null);
  let preview = $state<SharePreview | null>(null);
  let error = $state<string | null>(null);
  let installing = $state(false);
  // The friend's settings files: used unless the player says no.
  let useConfigs = $state(true);

  $effect(() => {
    const uuid = inv.uuid;
    (async () => {
      try {
        const d = await inviteDetails(uuid);
        if (!d?.share) throw new Error(t('That invite isn\'t there any more.'));
        manifest = d.share as ShareManifest;
        preview = await api.sharePreview(manifest);
      } catch (e) {
        error = errorText(e);
      }
    })();
  });

  const loaderName = (l: string) => ({ vanilla: 'Vanilla', fabric: 'Fabric', quilt: 'Quilt', forge: 'Forge', neoforge: 'NeoForge' })[l] ?? l;
  const size = (b: number) => (b > 1048576 ? t('{x} MB', { x: (b / 1048576).toFixed(1) }) : t('{n} KB', { n: Math.max(1, Math.round(b / 1024)) }));
  const short = (p: string) => p.replace(/^config\//, '');
  const folder = (p: string) => ({ mods: t('Mod'), resourcepacks: t('Resource pack'), shaderpacks: t('Shader') })[p.split('/')[0]] ?? '';

  function close() {
    sharedOpen.invite = null;
  }

  async function install() {
    if (!manifest) return;
    installing = true;
    try {
      const inst = await api.shareInstall(manifest, useConfigs && !!preview?.configs);
      await refreshInstances();
      toast(t('Installing {name}…', { name: inst.name }));
      void answerInvite(inv.uuid, 'accepted');
      close();
      go('instance', inst.id);
    } catch (e) {
      toast(errorText(e), 'error');
    } finally {
      installing = false;
    }
  }
</script>

<Modal title={t('{name} shared an instance', { name: inv.name })} subtitle={inv.share?.name ?? ''} width={560} onclose={close}>
  {#if error}
    <p class="err">{error}</p>
  {:else if !preview}
    <p class="quiet">{t('Looking up every file on Modrinth…')}</p>
  {:else}
    <div class="facts">
      <span><b>{preview.name}</b></span>
      <span>{t('Minecraft {x}', { x: preview.gameVersion })}</span>
      <span>{loaderName(preview.loader)}{preview.loaderVersion ? ` ${preview.loaderVersion}` : ''}</span>
    </div>

    {#if preview.pack}
      <p class="pack">
        <Package size={15} />
        {t('Installs the {pack} modpack from its own page first, then the changes below.', { pack: preview.pack.name ?? '' })}
      </p>
    {/if}

    <div class="files">
      {#each preview.files as f (f.path)}
        <div class="file">
          <ProjectIcon url={f.iconUrl} title={f.title} size={26} />
          <span class="title">{f.title}</span>
          <span class="meta">{folder(f.path)} · {f.version}</span>
        </div>
      {:else}
        <p class="quiet">{t('No mods: just the game and its loader.')}</p>
      {/each}
    </div>

    {#if preview.skipped.length}
      <details class="skipped">
        <summary>{preview.skipped.length === 1 ? t("1 file won't be installed (not on Modrinth)") : t("{n} files won't be installed (not on Modrinth)", { n: preview.skipped.length })}</summary>
        <ul>
          {#each preview.skipped as s (s)}<li>{s}</li>{/each}
        </ul>
      </details>
    {/if}

    {#if preview.configs}
      <div class="configs">
        <label class="cfg-head">
          <input type="checkbox" bind:checked={useConfigs} />
          <SlidersHorizontal size={15} />
          <span>
            <b>{t('Use {name}\'s settings', { name: inv.name })}</b>
            <small>{preview.configs.files.length === 1 ? t('1 settings file') : t('{n} settings files', { n: preview.configs.files.length })} · {size(preview.configs.bytes)} · {t('plain text, written after the mods install')}</small>
          </span>
        </label>
        <details>
          <summary>{t('See the files')}</summary>
          <ul>
            {#each preview.configs.files as f (f.path)}<li>{short(f.path)} <span class="meta">{size(f.size)}</span></li>{/each}
          </ul>
        </details>
        {#if preview.configs.links.length}
          <div class="links">
            <Globe size={14} />
            <div>
              <p>{t('Some of these settings mention websites. Mods may connect to them, which shows those sites your IP address. Untick the settings if you don\'t recognise them.')}</p>
              <ul>
                {#each preview.configs.links as l (l.path)}<li><b>{l.hosts.join(', ')}</b> <span class="meta">{short(l.path)}</span></li>{/each}
              </ul>
            </div>
          </div>
        {/if}
      </div>
    {/if}

    <div class="safety">
      <p>
        <ShieldCheck size={15} />
        {#if preview.configs && useConfigs}
          {t('Every mod comes from Modrinth (or the modpack\'s own page) and is checked before it\'s used. From {name} come only the plain-text settings files above: no mods, worlds or scripts.', { name: inv.name })}
        {:else}
          {t('Every file comes from Modrinth and is checked before it\'s used. Nothing is downloaded from {name}\'s computer, and no worlds, configs or scripts come along.', { name: inv.name })}
        {/if}
      </p>
      <p class="warn"><TriangleAlert size={15} /> {t('Mods run code on your computer. Only install instances from friends you trust.')}</p>
    </div>
  {/if}

  <div class="actions">
    <button class="btn" onclick={close}>{t('Not now')}</button>
    <button class="btn primary" disabled={!preview || installing} onclick={install}><Download size={15} /> {t('Install as a new instance')}</button>
  </div>
</Modal>

<style>
  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 14px;
    font-size: 13px;
    color: var(--muted);
  }
  .facts b {
    color: var(--text);
  }
  .pack {
    display: flex;
    gap: 8px;
    align-items: center;
    margin: 12px 0 0;
    font-size: 13px;
    color: var(--muted);
  }
  .files {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-top: 12px;
    max-height: 260px;
    overflow: auto;
    padding: 6px;
    border-radius: var(--radius-sm);
    background: var(--surface-2);
    border: 1px solid var(--stroke);
  }
  .file {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 6px;
  }
  .title {
    flex: 1;
    min-width: 0;
    font-size: 13.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta {
    font-size: 12px;
    color: var(--faint);
    white-space: nowrap;
  }
  .skipped {
    margin-top: 10px;
    font-size: 12.5px;
    color: var(--faint);
  }
  .skipped summary {
    cursor: pointer;
  }
  .skipped ul {
    margin: 6px 0 0;
    padding-left: 18px;
  }
  .configs {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: 12px;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    background: var(--surface-2);
    border: 1px solid var(--stroke);
    font-size: 12.5px;
    color: var(--faint);
  }
  .cfg-head {
    display: flex;
    align-items: center;
    gap: 10px;
    cursor: pointer;
    color: var(--accent);
  }
  .cfg-head span {
    display: flex;
    flex-direction: column;
    gap: 2px;
    color: var(--text);
  }
  .cfg-head b {
    font-size: 14px;
    font-weight: 620;
  }
  .cfg-head small {
    font-size: 12.5px;
    color: var(--faint);
  }
  .configs summary {
    cursor: pointer;
  }
  .configs ul {
    margin: 6px 0 0;
    padding-left: 18px;
    max-height: 140px;
    overflow: auto;
  }
  .links {
    display: flex;
    gap: 8px;
    color: #fbbf24;
  }
  .links :global(svg) {
    flex-shrink: 0;
    margin-top: 2px;
  }
  .links p {
    margin: 0;
    color: var(--muted);
    line-height: 1.5;
  }
  .links b {
    color: var(--text);
    font-weight: 600;
  }
  .safety {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: 14px;
  }
  .safety p {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    margin: 0;
    font-size: 12.5px;
    line-height: 1.5;
    color: var(--muted);
  }
  .safety :global(svg) {
    flex-shrink: 0;
    margin-top: 2px;
    color: #34d399;
  }
  .safety .warn :global(svg) {
    color: #fbbf24;
  }
  .quiet,
  .err {
    margin: 0;
    font-size: 13px;
    color: var(--muted);
  }
  .err {
    color: #fca5a5;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 18px;
  }
</style>
