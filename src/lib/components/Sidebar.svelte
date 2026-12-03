<script lang="ts">
  import { t } from '$lib/i18n.svelte';
  import { instanceIcon, instanceBanner } from '$lib/instanceImages';
  import { House, Library, Package, Server, Users, Images, Settings, Plus, ChevronRight, Pin, Contact, ChevronUp, Check } from '@lucide/svelte';
  import { social, onlineCount, socialAction, waitingCount } from '$lib/social.svelte';
  import { app, go, activeAccount, isRunning, openInstanceMenu, isPinned, setPinnedOrder } from '$lib/state.svelte';
  import { shownName } from '$lib/privacy.svelte';
  import type { View } from '$lib/types';
  import InstanceArt from './InstanceArt.svelte';
  import SkinHead from './SkinHead.svelte';

  const nav: { view: View | 'browse'; label: string; icon: typeof House; soon?: boolean }[] = [
    { view: 'home', label: t('Home'), icon: House },
    { view: 'library', label: t('Library'), icon: Library },
    { view: 'browse', label: t('Modpacks'), icon: Package },
    { view: 'servers', label: t('Servers'), icon: Server },
    { view: 'friends', label: t('Friends'), icon: Contact },
    { view: 'accounts', label: t('Accounts'), icon: Users },
    { view: 'screenshots', label: t('Screenshots'), icon: Images },
    { view: 'settings', label: t('Settings'), icon: Settings }
  ];

  const account = $derived(activeAccount());

  // With friends on, the account row shows your status and lets you change it.
  const me = $derived(social.status === 'ready' && social.accountId === account?.id ? social.data?.me ?? null : null);
  let statusOpen = $state(false);
  let statusEl = $state<HTMLDivElement>();

  function setStatus(offline: boolean) {
    statusOpen = false;
    if (me && me.appearOffline !== offline) socialAction('settings', { appearOffline: offline });
  }

  function closeStatus(e: MouseEvent) {
    if (statusOpen && statusEl && !statusEl.contains(e.target as Node)) statusOpen = false;
  }

  function onkeydown(e: KeyboardEvent) {
    if (statusOpen && e.key === 'Escape') statusOpen = false;
  }

  // Drag pinned instances up and down to reorder them. Pointer events rather than
  // HTML drag and drop, which the window's file drop handling swallows.
  let dragOrder = $state<string[] | null>(null);
  let dragId = $state<string | null>(null);
  let drag: { id: string; y: number; moved: boolean } | null = null;
  let suppressClick = false;
  let pinsEl = $state<HTMLDivElement>();

  function onpointerdown(e: PointerEvent, id: string) {
    if (e.button !== 0 || !isPinned(id)) return;
    drag = { id, y: e.clientY, moved: false };
  }

  function onpointermove(e: PointerEvent) {
    if (!drag) return;
    if (!drag.moved) {
      if (Math.abs(e.clientY - drag.y) < 5) return;
      drag.moved = true;
      dragId = drag.id;
      dragOrder = [...(app.settings?.pinnedInstances ?? [])].filter((id) => app.instances.some((i) => i.id === id));
    }
    const order = dragOrder!;
    const rows = [...(pinsEl?.querySelectorAll<HTMLElement>('[data-pinned]') ?? [])];
    // The row whose middle is nearest above the pointer decides the new spot.
    let target = 0;
    rows.forEach((row, i) => {
      const r = row.getBoundingClientRect();
      if (e.clientY > r.top + r.height / 2) target = i + 1;
    });
    const from = order.indexOf(drag.id);
    if (target > from) target--;
    if (target !== from) {
      const next = order.filter((id) => id !== drag!.id);
      next.splice(Math.min(target, next.length), 0, drag.id);
      dragOrder = next;
    }
  }

  async function onpointerup() {
    if (!drag) return;
    const moved = drag.moved;
    drag = null;
    if (!moved) return;
    // Swallow the click that follows this pointerup, but only that one.
    suppressClick = true;
    setTimeout(() => (suppressClick = false), 0);
    const order = dragOrder;
    dragId = null;
    if (order && JSON.stringify(order) !== JSON.stringify(app.settings?.pinnedInstances ?? [])) await setPinnedOrder(order);
    dragOrder = null;
  }

  function open(id: string) {
    if (suppressClick) {
      suppressClick = false;
      return;
    }
    go('instance', id);
  }
  // Pinned instances first (in the order they were pinned), then the rest, so the list
  // shows at least five.
  const pinned = $derived.by(() => {
    const ids = dragOrder ?? app.settings?.pinnedInstances ?? [];
    const top = ids.map((id) => app.instances.find((i) => i.id === id)).filter((i) => !!i);
    const rest = app.instances.filter((i) => !ids.includes(i.id));
    return [...top, ...rest.slice(0, Math.max(0, 5 - top.length))];
  });
</script>

<svelte:window {onpointermove} {onpointerup} onpointercancel={onpointerup} onclick={closeStatus} {onkeydown} />

<aside class="sidebar glass">
  <nav>
    {#each nav as item (item.view)}
      {@const Icon = item.icon}
      <button
        class="nav-item"
        class:active={app.view === item.view || (item.view === 'library' && app.view === 'instance')}
        disabled={item.soon}
        onclick={() => !item.soon && go(item.view as View)}
      >
        <Icon size={18} strokeWidth={1.9} />
        <span>{item.label}</span>
        {#if item.soon}<span class="soon">{t('Soon')}</span>{/if}
        {#if item.view === 'friends' && social.data}
          {#if waitingCount()}
            <span class="count ask" title={t('Friend requests and invites')}>{waitingCount()}</span>
          {:else if onlineCount()}
            <span class="count" title={t('Friends online')}>{onlineCount()}</span>
          {/if}
        {/if}
      </button>
    {/each}
  </nav>

  <div class="section">
    <div class="section-head">
      <span class="label">{t('Instances')}</span>
      <button class="add" aria-label={t('New instance')} onclick={() => (app.creating = true)}><Plus size={15} /></button>
    </div>
    <div class="pins" bind:this={pinsEl}>
      {#each pinned as inst (inst.id)}
        <button
          class="pin"
          class:active={app.view === 'instance' && app.selectedId === inst.id}
          class:dragging={dragId === inst.id}
          data-pinned={isPinned(inst.id) ? '' : undefined}
          title={isPinned(inst.id) ? t('Drag to reorder') : undefined}
          onpointerdown={(e) => onpointerdown(e, inst.id)}
          onclick={() => open(inst.id)}
          oncontextmenu={(e) => openInstanceMenu(e, inst)}
        >
          <span class="thumb"><InstanceArt loader={inst.loader} image={instanceIcon(inst) ?? instanceBanner(inst)} /></span>
          <span class="pin-text">
            <span class="pin-name">{inst.name}</span>
            <span class="pin-meta">{inst.gameVersion}</span>
          </span>
          {#if isRunning(inst.id)}<span class="live" title={t('Running')}></span>{:else if isPinned(inst.id)}<span class="pinned" title={t('Pinned')}><Pin size={12} /></span>{/if}
        </button>
      {:else}
        <p class="empty">{t('No instances yet')}</p>
      {/each}
    </div>
  </div>

  <div class="account" bind:this={statusEl}>
    <button class="acc-main" onclick={() => go('accounts')}>
      <span class="acc-head">
        <SkinHead accountId={account?.id ?? null} name={shownName(account?.username ?? '')} size={34} />
        {#if me}<span class="status-dot" class:on={!me.appearOffline}></span>{/if}
      </span>
      <span class="acc-text">
        <span class="acc-name">{account ? shownName(account.username) : t('Add account')}</span>
        {#if me}
          <span class="acc-meta" class:online={!me.appearOffline}>{me.appearOffline ? t('Appearing offline') : t('Online')}</span>
        {:else}
          <span class="acc-meta">{account ? (account.kind === 'microsoft' ? t('Microsoft') : t('Offline')) : t('Sign in to play')}</span>
        {/if}
      </span>
      {#if !me}<ChevronRight size={16} />{/if}
    </button>
    {#if me}
      <button class="status-btn" class:open={statusOpen} title={t('Set your status')} aria-label={t('Set your status')} aria-expanded={statusOpen} onclick={() => (statusOpen = !statusOpen)}>
        <ChevronUp size={15} />
      </button>
      {#if statusOpen}
        <div class="status-menu" role="menu">
          <button role="menuitem" onclick={() => setStatus(false)}>
            <span class="status-dot static on"></span>
            <span class="opt"><b>{t('Online')}</b><small>{t("Friends see you and what you're playing")}</small></span>
            {#if !me.appearOffline}<Check size={14} />{/if}
          </button>
          <button role="menuitem" onclick={() => setStatus(true)}>
            <span class="status-dot static"></span>
            <span class="opt"><b>{t('Appear offline')}</b><small>{t('You still see your friends')}</small></span>
            {#if me.appearOffline}<Check size={14} />{/if}
          </button>
        </div>
      {/if}
    {/if}
  </div>
</aside>

<style>
  .sidebar {
    width: 236px;
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    padding: 12px;
    gap: 18px;
    background: color-mix(in srgb, var(--surface) 58%, transparent);
    backdrop-filter: blur(14px);
  }
  nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .nav-item {
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    height: 36px;
    padding: 0 12px;
    border-radius: 7px;
    color: var(--muted);
    font-size: 13.5px;
    font-weight: 520;
    transition: background 0.15s var(--ease), color 0.15s var(--ease);
  }
  .nav-item:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.04);
    color: var(--text);
  }
  .nav-item.active {
    color: var(--text);
    background: var(--surface-2);
  }
  .nav-item.active :global(svg) {
    color: var(--accent);
  }
  /* Summit marker on the right of the active item. */
  .nav-item.active::after {
    content: '';
    position: absolute;
    right: 12px;
    top: 50%;
    margin-top: -3px;
    border-left: 4px solid transparent;
    border-right: 4px solid transparent;
    border-bottom: 6px solid var(--accent);
  }
  .nav-item:disabled {
    cursor: default;
    opacity: 0.55;
  }
  .soon {
    margin-left: auto;
    font-size: 10px;
    font-weight: 650;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    padding: 2px 7px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.07);
    color: var(--faint);
  }
  .count {
    margin-left: auto;
    min-width: 20px;
    padding: 1px 6px;
    border-radius: 99px;
    font-size: 11px;
    font-weight: 700;
    text-align: center;
    background: rgba(52, 211, 153, 0.16);
    color: #6ee7b7;
  }
  .count.ask {
    background: var(--accent);
    color: var(--on-accent);
  }
  .section {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .section-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 6px 8px 12px;
  }
  .add {
    width: 24px;
    height: 24px;
    border-radius: 7px;
    display: grid;
    place-items: center;
    color: var(--muted);
  }
  .add:hover {
    background: rgba(255, 255, 255, 0.08);
    color: var(--text);
  }
  .pins {
    display: flex;
    flex-direction: column;
    gap: 2px;
    overflow-y: auto;
  }
  .pin {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px;
    border-radius: 7px;
    text-align: left;
    transition: background 0.15s;
  }
  .pin:hover,
  .pin.active {
    background: rgba(255, 255, 255, 0.05);
  }
  .pin.dragging {
    background: var(--surface-2);
    box-shadow: 0 0 0 1px var(--stroke);
    cursor: grabbing;
  }
  .thumb {
    width: 32px;
    height: 32px;
    border-radius: 9px;
    overflow: hidden;
    flex-shrink: 0;
  }
  .pin-text,
  .acc-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
  }
  .pin-name,
  .acc-name {
    font-size: 13px;
    font-weight: 550;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pin-meta,
  .acc-meta {
    font-size: 11.5px;
    color: var(--faint);
  }
  .live {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--success);
    box-shadow: 0 0 0 3px rgba(52, 211, 153, 0.2);
    animation: pulse 1.6s ease-in-out infinite;
    margin-right: 4px;
  }
  .pinned {
    display: grid;
    place-items: center;
    color: var(--faint);
    margin-right: 2px;
  }
  .pin:hover .pinned,
  .pin.active .pinned {
    color: var(--accent);
  }
  @keyframes pulse {
    50% {
      box-shadow: 0 0 0 6px rgba(52, 211, 153, 0);
    }
  }
  .empty {
    margin: 0;
    padding: 6px 12px;
    font-size: 12.5px;
    color: var(--faint);
  }
  .account {
    position: relative;
    display: flex;
    align-items: center;
    border-radius: var(--radius-sm);
    background: var(--surface-2);
    border: 1px solid var(--stroke);
    color: var(--muted);
    transition: background 0.2s;
  }
  .account:hover {
    background: rgba(255, 255, 255, 0.07);
  }
  .acc-main {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px;
    color: inherit;
    text-align: left;
  }
  .acc-head {
    position: relative;
    display: inline-flex;
  }
  .status-dot {
    position: absolute;
    right: -3px;
    bottom: -3px;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--faint);
    border: 2.5px solid var(--surface-2);
  }
  .status-dot.on {
    background: #34d399;
  }
  .status-dot.static {
    position: static;
    width: 10px;
    height: 10px;
    border: none;
    flex-shrink: 0;
  }
  .acc-meta.online {
    color: #6ee7b7;
  }
  .status-btn {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    margin-right: 6px;
    border-radius: 8px;
    color: var(--faint);
    transition: background 0.15s, color 0.15s;
  }
  .status-btn:hover,
  .status-btn.open {
    background: rgba(255, 255, 255, 0.08);
    color: var(--text);
  }
  .status-menu {
    position: absolute;
    left: 0;
    right: 0;
    bottom: calc(100% + 6px);
    z-index: 20;
    display: flex;
    flex-direction: column;
    padding: 5px;
    border-radius: var(--radius-sm);
    background: var(--surface);
    border: 1px solid var(--stroke);
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.45);
  }
  .status-menu button {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 9px;
    border-radius: 7px;
    color: var(--text);
    text-align: left;
  }
  .status-menu button:hover {
    background: rgba(255, 255, 255, 0.07);
  }
  .opt {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .opt b {
    font-size: 13px;
    font-weight: 600;
  }
  .opt small {
    font-size: 11.5px;
    color: var(--faint);
  }
  .acc-name {
    color: var(--text);
  }
</style>
