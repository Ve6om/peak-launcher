<script lang="ts">
  import { t } from '$lib/i18n.svelte';
  import { untrack } from 'svelte';
  // Invite a friend: join the server you're on, and/or copy one of your
  // instances. Shows exactly what goes along before anything is sent: the
  // modpack it's based on, what you changed, and (only if you tick them)
  // your settings files.
  import { Server, Package, Info, Send, SlidersHorizontal, KeyRound, ChevronDown } from '@lucide/svelte';
  import Modal from './Modal.svelte';
  import Select from './Select.svelte';
  import { api } from '$lib/api';
  import { app, errorText } from '$lib/state.svelte';
  import { streaming, shownAddress } from '$lib/privacy.svelte';
  import { myJoin, sendInvite } from '$lib/social.svelte';
  import type { ShareConfig, ShareOutgoing } from '$lib/types';

  let {
    friend,
    onclose,
    instance = null,
    shareOnly = false
  }: {
    friend: { uuid: string; name: string };
    onclose: () => void;
    /** The instance this is about: the one being played, or the one being shared. */
    instance?: string | null;
    /** Opened from an instance's "Share with a friend": no "Join me". */
    shareOnly?: boolean;
  } = $props();

  const join = untrack(() => (shareOnly ? null : myJoin()));
  let withJoin = $state(!!join);
  let withShare = $state(!join);
  let instanceId = $state<string | null>(untrack(() => instance) ?? app.running[0] ?? app.selectedId ?? app.instances[0]?.id ?? null);
  const instanceName = $derived(app.instances.find((i) => i.id === instanceId)?.name ?? '');
  let outgoing = $state<ShareOutgoing | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let sending = $state(false);
  let sendError = $state<string | null>(null);

  // Settings files: off unless the player turns them on (or, for a pack Peak
  // has a record of, there are settings they changed from it).
  let withConfigs = $state(false);
  let picked = $state<Set<string>>(new Set());
  let showConfigs = $state(false);

  $effect(() => {
    const id = instanceId;
    if (!withShare || !id) return;
    outgoing = null;
    error = null;
    loading = true;
    api
      .shareOutgoing(id)
      .then((o) => {
        if (id !== instanceId) return;
        outgoing = o;
        // Ticked to start with: settings changed from the pack, or (with no
        // pack record) every settings file. Never ones that look secret.
        picked = new Set(o.configs.filter((c) => !c.secret && c.state !== 'new').map((c) => c.path));
        withConfigs = o.recorded && o.configs.some((c) => c.state === 'changed' && !c.secret);
        showConfigs = false;
      })
      .catch((e) => (error = errorText(e)))
      .finally(() => (loading = false));
  });

  // Where the friend's Peak gets the pack from, and whether its author makes
  // players download it by hand (CurseForge lets authors turn launchers off).
  const packSource = $derived.by(() => {
    const id = outgoing?.manifest.pack?.id ?? '';
    if (id.startsWith('cf:')) return 'CurseForge';
    if (id.startsWith('ftb:')) return 'FTB';
    if (id.startsWith('technic:')) return 'Technic';
    return 'Modrinth';
  });
  let packByHand = $state(false);
  $effect(() => {
    const pack = outgoing?.manifest.pack;
    packByHand = false;
    if (!pack?.id.startsWith('cf:')) return;
    api
      .modpackManualInfo(pack.id, pack.version)
      .then((info) => {
        if (outgoing?.manifest.pack?.id === pack.id) packByHand = !!info;
      })
      .catch(() => {});
  });
  const packName = $derived(outgoing?.manifest.pack ? [outgoing.manifest.pack.name, outgoing.manifest.pack.versionName].filter(Boolean).join(' ') : '');
  const pickedList = $derived(outgoing ? outgoing.configs.filter((c) => picked.has(c.path)) : []);
  const pickedBytes = $derived(pickedList.reduce((n, c) => n + c.size, 0));
  const configsOn = $derived(withShare && withConfigs && pickedList.length > 0);
  const canSend = $derived(!sending && !loading && ((withJoin && !!join) || (withShare && !!outgoing)));

  const groups = $derived.by(() => {
    const c = outgoing?.configs ?? [];
    return [
      { key: 'changed', title: t('Changed from the pack'), items: c.filter((x) => x.state === 'changed') },
      { key: 'new', title: t('Made by mods or added by you'), items: c.filter((x) => x.state === 'new') },
      { key: 'unknown', title: t('Settings files'), items: c.filter((x) => x.state === 'unknown') }
    ].filter((g) => g.items.length);
  });

  const size = (b: number) => (b > 1048576 ? t('{x} MB', { x: (b / 1048576).toFixed(1) }) : t('{n} KB', { n: Math.max(1, Math.round(b / 1024)) }));
  const short = (p: string) => p.replace(/^config\//, '');
  const fileName = (p: string) => p.split('/').pop() ?? p;

  function toggle(c: ShareConfig, on: boolean) {
    const next = new Set(picked);
    if (on) next.add(c.path);
    else next.delete(c.path);
    picked = next;
  }

  function setGroup(items: ShareConfig[], on: boolean) {
    const next = new Set(picked);
    for (const c of items) {
      if (on && !c.secret) next.add(c.path);
      else if (!on) next.delete(c.path);
    }
    picked = next;
  }

  async function send() {
    sending = true;
    sendError = null;
    try {
      let share = withShare ? outgoing?.manifest ?? null : null;
      if (share && configsOn && instanceId) {
        share = await api.shareWithConfigs(instanceId, share, pickedList.map((c) => c.path));
      }
      const ok = await sendInvite(friend.uuid, { join: withJoin ? join : null, share });
      if (ok) onclose();
    } catch (e) {
      sendError = errorText(e);
    } finally {
      sending = false;
    }
  }
</script>

<Modal
  title={shareOnly ? t('Share {instance} with {name}', { instance: instanceName, name: friend.name }) : t('Invite {name}', { name: friend.name })}
  subtitle={t('They\'ll see it in Peak and choose what to do.')}
  width={560}
  {onclose}
>
  <div class="options">
    {#if !shareOnly}
    <label class="option" class:off={!join}>
      <input type="checkbox" bind:checked={withJoin} disabled={!join} />
      <Server size={17} />
      <span>
        <b>{t('Join me')}</b>
        <small>
          {#if join?.server}
            {t('On {server}', { server: streaming() ? shownAddress(join.server.address) : join.server.name })}
          {:else}
            {t('Start the game and join a server from Peak first.')}
          {/if}
        </small>
      </span>
    </label>

    <label class="option">
      <input type="checkbox" bind:checked={withShare} disabled={!app.instances.length} />
      <Package size={17} />
      <span>
        <b>{instance ? t('Share {instance}', { instance: instanceName }) : t('Share an instance')}</b>
        <small>{t('They get a copy with the same versions and mods.')}</small>
      </span>
    </label>
    {/if}

    {#if withShare}
      <div class="share" class:alone={shareOnly}>
        {#if !instance}
          <Select
            value={instanceId}
            options={app.instances.map((i) => ({ value: i.id, label: i.name }))}
            onchange={(v: string | null) => (instanceId = v)}
          />
        {/if}
        {#if loading}
          <p class="quiet">{t('Checking what can go along…')}</p>
        {:else if error}
          <p class="err">{error}</p>
        {:else if outgoing}
          {#if outgoing.manifest.pack}
            <div class="based">
              <Package size={15} />
              <div>
                <b>{t('Modpack found: {pack}', { pack: packName })} <span class="source">{packSource}</span></b>
                <small>
                  {t('When {name} opens the invite, Peak asks them to install it from {source}, then adds your changes. Nothing installs until they say yes.', { name: friend.name, source: packSource })}
                </small>
                {#if packByHand}
                  <small class="hand">
                    {t('Its author doesn\'t let launchers download it, so Peak opens its CurseForge page for {name} and installs it as soon as the download finishes.', { name: friend.name })}
                  </small>
                {/if}
                {#if outgoing.diff}
                  {#if outgoing.diff.added.length || outgoing.diff.removed.length}
                    <details>
                      <summary>
                        {[
                          outgoing.diff.added.length ? t('you added {n}', { n: outgoing.diff.added.length }) : '',
                          outgoing.diff.removed.length ? t('you removed {n}', { n: outgoing.diff.removed.length }) : ''
                        ]
                          .filter(Boolean)
                          .join(' · ')}
                      </summary>
                      <ul>
                        {#each outgoing.diff.added as f (f)}<li class="plus">+ {fileName(f)}</li>{/each}
                        {#each outgoing.diff.removed as f (f)}<li class="minus">− {fileName(f)}</li>{/each}
                      </ul>
                    </details>
                  {:else}
                    <small>{t('No changes to its mods: your friend gets the pack as it is.')}</small>
                  {/if}
                {:else}
                  <small>{t('Peak can\'t tell which mods you changed from the pack (it was installed before Peak kept track, or in another launcher), so your friend gets the pack, then the same mods as you.')}</small>
                {/if}
              </div>
            </div>
          {/if}

          <p class="count">
            {#if outgoing.manifest.pack}
              {#if !outgoing.recorded}
                {t('Plus any of your mods the pack doesn\'t include, from Modrinth.')}
              {:else if outgoing.fromModrinth}
                {outgoing.fromModrinth === 1 ? t('Plus 1 file you added, from Modrinth.') : t('Plus {n} files you added, from Modrinth.', { n: outgoing.fromModrinth })}
              {/if}
            {:else}
              {outgoing.fromModrinth === 1 ? t('1 file from Modrinth goes along') : t('{n} files from Modrinth go along', { n: outgoing.fromModrinth })}
            {/if}
          </p>
          {#if outgoing.leftOut.length}
            <details class="left">
              <summary>{outgoing.leftOut.length === 1 ? t("1 file can't go along (not on Modrinth)") : t("{n} files can't go along (not on Modrinth)", { n: outgoing.leftOut.length })}</summary>
              <ul>
                {#each outgoing.leftOut as f (f)}<li>{f}</li>{/each}
              </ul>
            </details>
          {/if}

          {#if outgoing.configs.length}
            <div class="configs">
              <label class="cfg-head">
                <input type="checkbox" bind:checked={withConfigs} />
                <SlidersHorizontal size={15} />
                <span>
                  <b>{t('Include my settings')}</b>
                  <small>
                    {#if withConfigs}
                      {pickedList.length === 1 ? t('1 settings file') : t('{n} settings files', { n: pickedList.length })} · {size(pickedBytes)}
                    {:else if outgoing.recorded}
                      {t('Config files you changed from the pack, like keybind mods, minimap and shader settings.')}
                    {:else}
                      {t('Config files for the mods, like minimap, HUD and shader settings.')}
                    {/if}
                  </small>
                </span>
                {#if withConfigs}
                  <button class="link" type="button" onclick={(e) => { e.preventDefault(); showConfigs = !showConfigs; }}>
                    {showConfigs ? t('Hide list') : t('Choose files')}
                    <ChevronDown size={13} class={showConfigs ? 'flip' : ''} />
                  </button>
                {/if}
              </label>

              {#if withConfigs && showConfigs}
                <div class="cfg-list">
                  {#each groups as g (g.key)}
                    <div class="cfg-group">
                      <div class="cfg-title">
                        <span>{g.title}</span>
                        <button class="link" type="button" onclick={() => setGroup(g.items, !g.items.every((c) => c.secret || picked.has(c.path)))}>
                          {g.items.every((c) => c.secret || picked.has(c.path)) ? t('Untick all') : t('Tick all')}
                        </button>
                      </div>
                      {#each g.items as c (c.path)}
                        <label class="cfg">
                          <input type="checkbox" checked={picked.has(c.path)} onchange={(e) => toggle(c, e.currentTarget.checked)} />
                          <span class="cfg-path" title={c.path}>{short(c.path)}</span>
                          {#if c.secret}
                            <span class="secret" title={t('This file looks like it holds a password, token or key. Only send it if you\'re sure.')}><KeyRound size={12} /> {t('May hold a key')}</span>
                          {/if}
                          <span class="cfg-size">{size(c.size)}</span>
                        </label>
                      {/each}
                    </div>
                  {/each}
                  {#if outgoing.configsPassedOver}
                    <p class="quiet small">
                      {outgoing.configsPassedOver === 1
                        ? t('1 other file in those folders isn\'t a plain settings file, so it stays here.')
                        : t('{n} other files in those folders aren\'t plain settings files, so they stay here.', { n: outgoing.configsPassedOver })}
                    </p>
                  {/if}
                </div>
              {/if}
              {#if withConfigs && outgoing.configs.some((c) => c.secret && !picked.has(c.path))}
                <p class="quiet small"><KeyRound size={12} /> {t('Files that look like they hold a password or key are left out unless you tick them.')}</p>
              {/if}
            </div>
          {/if}
        {/if}
      </div>
    {/if}
  </div>

  <p class="note">
    <Info size={14} />
    {#if configsOn}
      {t('The list of mods and the settings files you picked are sent, never mods themselves, worlds, scripts or anything else. Your friend\'s Peak downloads mods from Modrinth itself and shows them everything first.')}
    {:else if withShare && outgoing?.manifest.pack}
      {t('Only the modpack\'s name and version and the list of your changes are sent, never files, worlds or settings. Your friend\'s Peak downloads the pack from {source} and other mods from Modrinth itself.', { source: packSource })}
    {:else}
      {t('Only the list of mods, resource packs and shaders is sent, never files, worlds, configs or settings. Your friend\'s Peak downloads everything from Modrinth itself.')}
    {/if}
  </p>
  {#if sendError}<p class="err send-err">{sendError}</p>{/if}

  <div class="actions">
    <button class="btn" onclick={onclose}>{t('Cancel')}</button>
    <button class="btn primary" disabled={!canSend} onclick={send}><Send size={15} /> {sending ? t('Sending…') : t('Send invite')}</button>
  </div>
</Modal>

<style>
  .options {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .option {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    border-radius: var(--radius-sm);
    background: var(--surface-2);
    border: 1px solid var(--stroke);
    cursor: pointer;
    color: var(--accent);
  }
  .option.off {
    opacity: 0.6;
    cursor: default;
  }
  .option span,
  .cfg-head span {
    display: flex;
    flex-direction: column;
    gap: 2px;
    color: var(--text);
    min-width: 0;
  }
  .option b,
  .cfg-head b {
    font-size: 14px;
    font-weight: 620;
  }
  .option small,
  .cfg-head small,
  .based small {
    font-size: 12.5px;
    color: var(--faint);
    line-height: 1.45;
  }
  .share {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 4px 2px 0 40px;
  }
  .share.alone {
    padding: 0;
  }
  .based {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--stroke);
    color: var(--accent);
  }
  .based :global(svg) {
    flex-shrink: 0;
    margin-top: 2px;
  }
  .based > div {
    display: flex;
    flex-direction: column;
    gap: 3px;
    color: var(--text);
    min-width: 0;
  }
  .based b {
    font-size: 13.5px;
    font-weight: 600;
  }
  .source {
    margin-left: 6px;
    padding: 1px 7px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 560;
    color: var(--muted);
    background: rgba(255, 255, 255, 0.06);
    vertical-align: 1px;
  }
  .based small.hand {
    color: var(--muted);
  }
  .plus {
    color: #86efac;
  }
  .minus {
    color: #fca5a5;
  }
  .count,
  .quiet,
  .err {
    margin: 0;
    font-size: 13px;
    color: var(--muted);
  }
  .small {
    font-size: 12px;
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .err {
    color: #fca5a5;
  }
  .send-err {
    margin-top: 10px;
  }
  details {
    font-size: 12.5px;
    color: var(--faint);
  }
  summary {
    cursor: pointer;
  }
  ul {
    margin: 6px 0 0;
    padding-left: 18px;
    max-height: 120px;
    overflow: auto;
  }
  .based ul {
    padding-left: 2px;
    list-style: none;
  }
  .configs {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    background: var(--surface-2);
    border: 1px solid var(--stroke);
  }
  .cfg-head {
    display: flex;
    align-items: center;
    gap: 10px;
    cursor: pointer;
    color: var(--accent);
  }
  .cfg-head span {
    flex: 1;
  }
  .link {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    background: none;
    border: 0;
    padding: 0;
    font: inherit;
    font-size: 12.5px;
    color: var(--accent);
    cursor: pointer;
    white-space: nowrap;
  }
  .link :global(.flip) {
    transform: rotate(180deg);
  }
  .cfg-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
    max-height: 240px;
    overflow: auto;
    padding-right: 4px;
  }
  .cfg-group {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .cfg-title {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 11.5px;
    font-weight: 600;
    letter-spacing: 0.02em;
    text-transform: uppercase;
    color: var(--faint);
    padding: 2px 0;
  }
  .cfg {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 3px 0;
    font-size: 12.5px;
    cursor: pointer;
  }
  .cfg-path {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text);
  }
  .cfg-size {
    color: var(--faint);
    white-space: nowrap;
  }
  .secret {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    padding: 1px 6px;
    border-radius: 999px;
    background: rgba(251, 191, 36, 0.12);
    color: #fbbf24;
    white-space: nowrap;
  }
  .note {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    margin: 16px 0 0;
    font-size: 12.5px;
    line-height: 1.5;
    color: var(--faint);
  }
  .note :global(svg) {
    flex-shrink: 0;
    margin-top: 2px;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 18px;
  }
</style>
