<script lang="ts">
  import { t } from '$lib/i18n.svelte';
  import { Plus, FolderOpen, RefreshCw, Trash2, CircleArrowUp, Search, LoaderCircle, Puzzle, Palette, Sun, List, ArrowDownUp, Undo2, ScrollText, ExternalLink } from '@lucide/svelte';
  import ContentBrowser from './ContentBrowser.svelte';
  import ProjectIcon from './ProjectIcon.svelte';
  import Switch from './Switch.svelte';
  import LinkedModsDialog from './LinkedModsDialog.svelte';
  import ModVersionDialog from './ModVersionDialog.svelte';
  import { api } from '$lib/api';
  import { toast, errorText, isRunning, requestInstall, ago } from '$lib/state.svelte';
  import { CONTENT_KINDS, type ContentKind, type Instance, type InstalledItem, type LinkedMod, type ModSide, type UpdateInfo } from '$lib/types';

  let { inst }: { inst: Instance } = $props();

  let kind = $state<ContentKind>('mod');
  /** Installed list, or the browser for adding more to this instance. */
  let mode = $state<'installed' | 'browse'>('installed');
  let items = $state<InstalledItem[]>([]);
  let updates = $state<Record<string, UpdateInfo>>({});
  /** Changelogs shown in the update list, by file name ('loading' while fetched). */
  let notes = $state<Record<string, { text: string; url: string } | 'loading'>>({});

  /** Plain text from a changelog: CurseForge sends HTML, Modrinth Markdown. */
  function readable(text: string, html: boolean) {
    if (html) {
      const doc = new DOMParser().parseFromString(text.replace(/<br\s*\/?>/gi, '\n').replace(/<\/(p|li|h\d|div)>/gi, '\n'), 'text/html');
      return (doc.body.textContent ?? '').replace(/\n{3,}/g, '\n\n').trim();
    }
    return text
      .replace(/!\[[^\]]*\]\([^)]*\)/g, '')
      .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
      .replace(/^#{1,6}\s*/gm, '')
      .replace(/(\*\*|__)(.*?)\1/g, '$2')
      .replace(/^\s*[-*]\s+/gm, '• ')
      .trim();
  }

  async function toggleNotes(item: InstalledItem) {
    if (notes[item.fileName]) {
      delete notes[item.fileName];
      return;
    }
    const u = updates[item.fileName];
    if (!u) return;
    notes[item.fileName] = 'loading';
    try {
      const c = await api.contentChangelog(u.projectId, u.versionId);
      notes[item.fileName] = { text: c.text ? readable(c.text, c.html) : '', url: c.url };
    } catch (e) {
      delete notes[item.fileName];
      toast(errorText(e), 'error');
    }
  }
  let loading = $state(true);
  let checking = $state(false);
  let busy = $state(new Set<string>());
  let filter = $state('');
  const kindIcons = { mod: Puzzle, resourcepack: Palette, shader: Sun } as const;
  const label = $derived(CONTENT_KINDS.find((k) => k.id === kind)!);
  const running = $derived(isRunning(inst.id));

  async function refresh() {
    loading = true;
    try {
      items = await api.contentList(inst.id, kind);
      loadUndo();
      if (kind === 'mod') loadModInfo();
    } catch (e) {
      toast(errorText(e), 'error');
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    kind;
    inst.id;
    updates = {};
    refresh();
  });

  const shown = $derived(
    items.filter((i) => !filter.trim() || i.title.toLowerCase().includes(filter.toLowerCase()) || i.fileName.toLowerCase().includes(filter.toLowerCase()))
  );

  async function withBusy(key: string, fn: () => Promise<unknown>) {
    busy = new Set([...busy, key]);
    try {
      await fn();
    } catch (e) {
      toast(errorText(e), 'error');
    } finally {
      busy.delete(key);
      busy = new Set(busy);
    }
  }

  /** Open prompt about mods that depend on (or are needed by) the one being changed. */
  let linkPrompt = $state<null | {
    action: 'disable' | 'remove' | 'enable';
    item: InstalledItem;
    links: LinkedMod[];
    resolve: (choice: 'all' | 'only' | null) => void;
  }>(null);

  /**
   * Mods to change along with `item`, after asking. Returns null if the user
   * cancelled. Only mods have dependencies; other content goes straight through.
   */
  async function withLinked(item: InstalledItem, action: 'disable' | 'remove' | 'enable'): Promise<LinkedMod[] | null> {
    if (kind !== 'mod') return [];
    let links: LinkedMod[] = [];
    try {
      links = await api.contentLinked(inst.id, item.fileName, action);
    } catch {
      return []; // Can't read the mods; don't block the change.
    }
    if (!links.length) return [];
    const choice = await new Promise<'all' | 'only' | null>((resolve) => (linkPrompt = { action, item, links, resolve }));
    linkPrompt = null;
    if (choice === null) return null;
    return choice === 'all' ? links : [];
  }

  async function toggle(item: InstalledItem, enabled: boolean) {
    const links = await withLinked(item, enabled ? 'enable' : 'disable');
    if (links === null) {
      // The switch already moved; put it back.
      items = items.map((x) => ({ ...x }));
      return;
    }
    await withBusy(item.fileName, async () => {
      await api.contentSetEnabled(inst.id, kind, item.fileName, enabled);
      for (const l of links) await api.contentSetEnabled(inst.id, kind, l.fileName, enabled);
    });
    if (links.length) toast(enabled ? t('Enabled {title} and {length} more', { title: item.title, length: links.length }) : t('Disabled {title} and {length} more', { title: item.title, length: links.length }));
    await refresh();
  }

  async function remove(item: InstalledItem) {
    const links = await withLinked(item, 'remove');
    if (links === null) return;
    await withBusy(item.fileName, async () => {
      await api.contentRemove(inst.id, kind, item.fileName);
      for (const l of links) await api.contentRemove(inst.id, kind, l.fileName);
    });
    toast(links.length ? t('Removed {title} and {length} more', { title: item.title, length: links.length }) : t('Removed {title}', { title: item.title }));
    await refresh();
  }

  async function checkUpdates() {
    checking = true;
    try {
      const list = await api.contentUpdates(inst.id, kind);
      updates = Object.fromEntries(list.map((u) => [u.fileName, u]));
      toast(list.length ? (list.length > 1 ? t('{length} updates available', { length: list.length }) : t('{length} update available', { length: list.length })) : t('Everything is up to date'), list.length ? 'info' : 'success');
    } catch (e) {
      toast(errorText(e), 'error');
    } finally {
      checking = false;
    }
  }

  async function update(item: InstalledItem) {
    const u = updates[item.fileName];
    if (!u) return;
    let ok = false;
    await withBusy(item.fileName, async () => {
      ok = await requestInstall(inst.id, kind, u.projectId, u.versionId);
    });
    if (ok) delete updates[item.fileName];
    await refresh();
  }

  /** Installed item whose version is being changed. */
  let changing = $state<InstalledItem | null>(null);

  async function switchVersion(item: InstalledItem, versionId: string) {
    changing = null;
    let ok = false;
    await withBusy(item.fileName, async () => {
      ok = await requestInstall(inst.id, kind, item.projectId!, versionId);
    });
    if (ok) delete updates[item.fileName];
    await refresh();
  }

  // ---- mod info: client-only mods, and mods missing something they need ----
  let sides = $state<Record<string, ModSide>>({});
  let missing = $state<Record<string, { missing: string[]; turnedOff: string[] }>>({});
  let sidesFor = '';
  async function loadModInfo() {
    const id = inst.id;
    api
      .contentMissing(id)
      .then((list) => (missing = Object.fromEntries(list.map((m) => [m.fileName, m]))))
      .catch(() => {});
    // Which side a mod runs on barely changes; look once per instance visit.
    if (sidesFor !== id) {
      sidesFor = id;
      api
        .serverPackAnalyze(id)
        .then((list) => (sides = Object.fromEntries(list.map((s) => [s.fileName, s]))))
        .catch(() => {});
    }
  }
  const pretty = (id: string) => id.replace(/[-_]/g, ' ').replace(/\b\w/g, (c) => c.toUpperCase());

  /** Put back what a mod needs: turn it on if it's there, else find and install it. */
  async function provide(item: InstalledItem) {
    const m = missing[item.fileName];
    if (!m) return;
    await withBusy(item.fileName, async () => {
      if (m.turnedOff.length) {
        for (const f of m.turnedOff) await api.contentSetEnabled(inst.id, 'mod', f, true);
        toast(m.turnedOff.length === 1 ? t('Turned it back on') : t('Turned them back on'), 'success');
        return;
      }
      for (const id of m.missing) {
        const pid = await api.crashFindMod(inst.id, id, pretty(id));
        if (!pid) {
          toast(t('Couldn\'t find {pretty} for this Minecraft version and loader. Try searching under Add mods.', { pretty: pretty(id) }), 'error');
          continue;
        }
        await requestInstall(inst.id, 'mod', pid);
      }
    });
    await refresh();
  }

  /** The last update in this instance that can be put back. */
  let undo = $state<{ count: number; when: string } | null>(null);
  async function loadUndo() {
    undo = await api.contentUndoInfo(inst.id).catch(() => null);
  }
  $effect(() => {
    inst.id;
    loadUndo();
  });
  async function undoUpdate() {
    try {
      const n = await api.contentUndo(inst.id);
      toast((n === 1 ? t('Put back {n} file from before the update', { n }) : t('Put back {n} files from before the update', { n })), 'success');
    } catch (e) {
      toast(errorText(e), 'error');
    }
    await loadUndo();
    await refresh();
  }

  /** Installed items with an update, in list order. */
  const updatable = $derived(items.filter((i) => updates[i.fileName]));

  async function updateAll() {
    for (const item of updatable) await update(item);
    toast(t('Updates installed'), 'success');
  }

  const size = (b: number) => (b > 1048576 ? t('{x} MB', { x: (b / 1048576).toFixed(1) }) : t('{n} KB', { n: Math.max(1, Math.round(b / 1024)) }));
</script>

<div class="content">
  <div class="bar">
    <div class="seg">
      {#each CONTENT_KINDS as k (k.id)}
        {@const Icon = kindIcons[k.id]}
        <button class:active={kind === k.id} onclick={() => (kind = k.id)}><Icon size={14} /> {t(k.label)}</button>
      {/each}
    </div>
    <div class="seg mode">
      <button class:active={mode === 'installed'} onclick={() => (mode = 'installed')}><List size={14} /> {t('Installed ({length})', { length: items.length })}</button>
      <button class:active={mode === 'browse'} onclick={() => (mode = 'browse')}><Plus size={14} /> {t('Add {label}', { label: t(label.label.toLowerCase()) })}</button>
    </div>
    {#if mode === 'installed'}
      <div class="filter">
        <Search size={14} />
        <input bind:value={filter} placeholder={t('Filter {label}', { label: t(label.label.toLowerCase()) })} />
      </div>
      <button class="btn" title={t('Open folder')} onclick={() => api.openContentFolder(inst.id, kind)}><FolderOpen size={15} /></button>
      <button class="btn" onclick={checkUpdates} disabled={checking || !items.length}>
        {#if checking}<LoaderCircle size={15} class="spin" />{:else}<RefreshCw size={15} />{/if} {t('Check for updates')}
      </button>
      {#if undo}
        <button class="btn" onclick={undoUpdate} disabled={running} title={(undo.count === 1 ? t('Put back the {count} file replaced {ago}', { count: undo.count, ago: ago(undo.when).toLowerCase() }) : t('Put back the {count} files replaced {ago}', { count: undo.count, ago: ago(undo.when).toLowerCase() }))}>
          <Undo2 size={15} /> {t('Undo last update')}
        </button>
      {/if}
    {/if}
  </div>

  {#if running}
    <p class="note">{t('The game is running. Changes apply the next time you launch.')}</p>
  {/if}

  {#if mode === 'installed' && updatable.length}
    <div class="updates glass">
      <div class="updates-head">
        <b>{(updatable.length > 1 ? t('{length} updates available', { length: updatable.length }) : t('{length} update available', { length: updatable.length }))}</b>
        <button class="btn ghost" onclick={() => (updates = {})}>{t('Hide')}</button>
        <button class="btn primary" onclick={updateAll} disabled={running}><CircleArrowUp size={15} /> {t('Update all')}</button>
      </div>
      {#each updatable as item (item.fileName)}
        <div class="urow">
          <ProjectIcon url={item.iconUrl} title={item.title} size={28} />
          <span class="uname">{item.title}</span>
          <span class="uver">{item.versionNumber ?? t('Unknown')} <span class="arrow">→</span> <b>{updates[item.fileName].versionNumber}</b></span>
          <button class="btn ghost icon" class:on={!!notes[item.fileName]} title={t('What\'s new')} aria-label={t('What\'s new in {title}', { title: item.title })} onclick={() => toggleNotes(item)}>
            {#if notes[item.fileName] === 'loading'}<LoaderCircle size={14} class="spin" />{:else}<ScrollText size={14} />{/if}
          </button>
          <button class="btn upd" disabled={busy.has(item.fileName)} onclick={() => update(item)}>
            {#if busy.has(item.fileName)}<LoaderCircle size={14} class="spin" />{:else}<CircleArrowUp size={14} />{/if} {t('Update')}
          </button>
        </div>
        {@const n = notes[item.fileName]}
        {#if n && n !== 'loading'}
          <div class="notes">
            {#if n.text}<p>{n.text.length > 4000 ? `${n.text.slice(0, 4000)}…` : n.text}</p>{:else}<p class="none">{t('No changelog was given for this version.')}</p>{/if}
            <button class="link" onclick={() => api.openUrl(n.url)}><ExternalLink size={12} /> {t('Open its page')}</button>
          </div>
        {/if}
      {/each}
    </div>
  {/if}

  {#if mode === 'browse'}
    <ContentBrowser {inst} {kind} onchanged={refresh} />
  {:else if loading && !items.length}
    <div class="empty"><LoaderCircle size={20} class="spin" /></div>
  {:else if !items.length}
    <div class="empty glass">
      <h3>{t('No {label} yet', { label: t(label.label.toLowerCase()) })}</h3>
      <p>
        {kind === 'mod' && inst.loader === 'vanilla'
          ? t('This is a vanilla instance. Pick a mod loader in Settings to use mods.')
          : t('Find {label} on Modrinth or CurseForge, or drop files into the folder.', { label: t(label.label.toLowerCase()) })}
      </p>
      <button class="btn primary" onclick={() => (mode = 'browse')}><Plus size={15} /> {t('Add {label}', { label: t(label.label.toLowerCase()) })}</button>
    </div>
  {:else}
    <div class="list glass">
      {#each shown as item (item.fileName)}
        <div class="item" class:disabled={!item.enabled}>
          <ProjectIcon url={item.iconUrl} title={item.title} size={40} />
          <div class="text">
            <b>
              {item.title}{#if item.projectId?.startsWith('cf:')}<span class="src">{t('CurseForge')}</span>{/if}
              {#if kind === 'mod' && sides[item.fileName]?.clientOnly}
                <span class="tag side" title="{sides[item.fileName].reason}{sides[item.fileName].sure ? '' : ' (best guess)'}">{t('Client only')}</span>
              {/if}
              {#if item.enabled && missing[item.fileName]}
                {@const m = missing[item.fileName]}
                <button
                  class="tag needs"
                  title={m.turnedOff.length ? t('{turnedOff} is turned off. Click to turn it back on.', { turnedOff: m.turnedOff.join(', ') }) : t('Not installed. Click to find and install {map}.', { map: m.missing.map(pretty).join(', ') })}
                  disabled={busy.has(item.fileName)}
                  onclick={() => provide(item)}
                >
                  {t('Needs {map}{x}', { map: m.missing.map(pretty).join(', '), x: m.turnedOff.length ? ` ${t('(turned off)')}` : '' })}
                </button>
              {/if}
            </b>
            <span>
              {#if item.projectId}
                <button class="ver" title={t('Change version')} onclick={() => (changing = item)}>{item.versionNumber ?? t('Unknown version')}</button>
              {:else}
                {item.versionNumber ?? t('Unknown version')}
              {/if}
              · {item.fileName.replace(/\.disabled$/, '')} · {size(item.size)}
            </span>
          </div>
          {#if updates[item.fileName]}
            <button class="btn upd" disabled={busy.has(item.fileName)} onclick={() => update(item)}>
              <CircleArrowUp size={14} /> {updates[item.fileName].versionNumber}
            </button>
          {/if}
          {#if item.projectId}
            <button class="btn ghost icon swap" title={t('Change version')} aria-label={t('Change version of {title}', { title: item.title })} disabled={busy.has(item.fileName)} onclick={() => (changing = item)}>
              <ArrowDownUp size={15} />
            </button>
          {/if}
          <Switch disabled={busy.has(item.fileName)} label={t('Enable {title}', { title: item.title })} bind:checked={() => item.enabled, (v) => toggle(item, v)} />
          <button class="btn ghost icon del" title={t('Remove')} aria-label={t('Remove {title}', { title: item.title })} disabled={busy.has(item.fileName)} onclick={() => remove(item)}>
            <Trash2 size={15} />
          </button>
        </div>
      {/each}
    </div>
    <p class="count">{t('{length} {x} · {length2} disabled', { length: items.length, x: items.length === 1 ? t(label.single) : t(label.label.toLowerCase()), length2: items.filter((i) => !i.enabled).length })}</p>
  {/if}
</div>

{#if changing}
  {@const item = changing}
  <ModVersionDialog instanceId={inst.id} {kind} {item} onpick={(v) => switchVersion(item, v)} onclose={() => (changing = null)} />
{/if}

{#if linkPrompt}
  <LinkedModsDialog action={linkPrompt.action} name={linkPrompt.item.title} links={linkPrompt.links} onchoose={linkPrompt.resolve} />
{/if}

<style>
  .content {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .bar .seg button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .mode button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .filter {
    flex: 1;
    min-width: 160px;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 38px;
    padding: 0 12px;
    border-radius: 12px;
    background: rgba(0, 0, 0, 0.2);
    border: 1px solid var(--stroke);
    color: var(--faint);
  }
  .filter input {
    flex: 1;
    min-width: 0;
    background: none;
    border: 0;
    outline: none;
    font-size: 13px;
    color: var(--text);
  }
  .note {
    margin: 0;
    font-size: 12.5px;
    color: #fde68a;
  }
  .list {
    padding: 6px;
    display: flex;
    flex-direction: column;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 8px 8px 10px;
    border-radius: 12px;
    transition: background 0.15s, opacity 0.2s;
    /* Big modpacks list hundreds of mods: skip drawing the ones out of view. */
    content-visibility: auto;
    contain-intrinsic-size: auto 56px;
  }
  .item:hover {
    background: rgba(255, 255, 255, 0.04);
  }
  .item.disabled {
    opacity: 0.5;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .text b {
    font-size: 13.5px;
    font-weight: 600;
  }
  .text span {
    font-size: 11.5px;
    color: var(--faint);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .src {
    margin-left: 8px;
    padding: 1px 6px;
    border-radius: 6px;
    font-size: 10px;
    font-weight: 650;
    letter-spacing: 0.03em;
    color: #fdba74;
    background: rgba(249, 115, 22, 0.12);
    vertical-align: middle;
  }
  .tag {
    margin-left: 6px;
    padding: 1px 6px;
    border-radius: 6px;
    border: 0;
    font: inherit;
    font-size: 10px;
    font-weight: 650;
    letter-spacing: 0.02em;
    vertical-align: middle;
  }
  .side {
    color: #c4b5fd;
    background: rgba(139, 92, 246, 0.14);
  }
  .needs {
    color: #fde68a;
    background: rgba(250, 204, 21, 0.14);
    cursor: pointer;
  }
  .needs:hover {
    background: rgba(250, 204, 21, 0.24);
  }
  .upd {
    height: 30px;
    font-size: 12px;
    color: #a5f3fc;
    border-color: color-mix(in srgb, var(--accent-2) 40%, transparent);
    background: color-mix(in srgb, var(--accent-2) 10%, transparent);
  }
  .updates {
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-height: 420px;
    overflow-y: auto;
  }
  .updates-head {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 2px 4px 8px 8px;
  }
  .updates-head b {
    flex: 1;
    font-size: 13.5px;
    font-weight: 600;
  }
  .urow {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 5px 6px 5px 8px;
    border-radius: 10px;
  }
  .urow:hover {
    background: rgba(255, 255, 255, 0.04);
  }
  .uname {
    flex: 1;
    min-width: 0;
    font-size: 13px;
    font-weight: 550;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .notes {
    margin: 0 8px 6px 46px;
    padding: 8px 10px;
    border-radius: 8px;
    background: rgba(0, 0, 0, 0.2);
    border: 1px solid var(--stroke);
  }
  .notes p {
    margin: 0;
    max-height: 160px;
    overflow-y: auto;
    font-size: 12px;
    line-height: 1.5;
    white-space: pre-wrap;
    word-break: break-word;
    color: var(--muted);
  }
  .notes .none {
    color: var(--faint);
  }
  .notes .link {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-top: 6px;
    font-size: 11.5px;
    color: var(--accent);
  }
  .uver {
    max-width: 45%;
    font-size: 11.5px;
    color: var(--faint);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .uver b {
    color: var(--text);
    font-weight: 600;
  }
  .arrow {
    margin: 0 3px;
  }
  .del,
  .swap {
    color: var(--faint);
  }
  .swap:hover {
    color: var(--text);
  }
  .ver {
    padding: 0;
    border: 0;
    background: none;
    font: inherit;
    color: inherit;
    cursor: pointer;
    text-decoration: underline dotted;
    text-underline-offset: 2px;
  }
  .ver:hover {
    color: var(--text);
  }
  .del:hover {
    color: #fda4af;
  }
  .count {
    margin: 0;
    font-size: 12px;
    color: var(--faint);
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 44px;
    text-align: center;
    color: var(--muted);
  }
  .empty h3 {
    color: var(--text);
    font-size: 16px;
  }
  .empty p {
    margin: 0 0 6px;
    font-size: 13px;
    max-width: 420px;
  }
</style>
