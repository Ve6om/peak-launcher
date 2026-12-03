<script lang="ts">
  import { t } from '$lib/i18n.svelte';
  // "Share with a friend" from an instance's right-click menu: pick who, then
  // the invite dialog shows exactly what goes along before it's sent.
  import { Search, UsersRound } from '@lucide/svelte';
  import Modal from './Modal.svelte';
  import SkinHead from './SkinHead.svelte';
  import InviteFriendDialog from './InviteFriendDialog.svelte';
  import { go } from '$lib/state.svelte';
  import { social, friendSkins, loadFriendSkin, sentTo } from '$lib/social.svelte';
  import type { Instance } from '$lib/types';

  let { inst, onclose }: { inst: Instance; onclose: () => void } = $props();

  let query = $state('');
  let picked = $state<{ uuid: string; name: string } | null>(null);

  const ready = $derived(social.status === 'ready' && !!social.data);
  // Online friends first, then by name.
  const friends = $derived(
    (social.data?.friends ?? [])
      .filter((f) => f.name.toLowerCase().includes(query.trim().toLowerCase()))
      .sort((a, b) => Number(b.online) - Number(a.online) || a.name.localeCompare(b.name))
  );

  $effect(() => {
    for (const f of friends) loadFriendSkin(f.uuid);
  });
</script>

{#if picked}
  <InviteFriendDialog friend={picked} instance={inst.id} shareOnly onclose={() => onclose()} />
{:else}
  <Modal title={t('Share {instance} with a friend', { instance: inst.name })} subtitle={t('They get a copy with the same versions and mods.')} width={440} {onclose}>
    {#if !ready}
      <div class="empty">
        <UsersRound size={22} />
        <p>{social.status === 'signing-in' ? t('Signing in to friends…') : t('Turn on friends to share with them.')}</p>
        {#if social.status !== 'signing-in'}
          <button class="btn" onclick={() => (onclose(), go('friends'))}>{t('Go to Friends')}</button>
        {/if}
      </div>
    {:else if !social.data?.friends.length}
      <div class="empty">
        <UsersRound size={22} />
        <p>{t('No friends yet. Add someone by their Minecraft name on the Friends page.')}</p>
        <button class="btn" onclick={() => (onclose(), go('friends'))}>{t('Go to Friends')}</button>
      </div>
    {:else}
      <label class="search">
        <Search size={15} />
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={query} placeholder={t('Search friends')} spellcheck="false" autocomplete="off" autofocus />
      </label>
      <div class="list">
        {#each friends as f (f.uuid)}
          <button class="friend" onclick={() => (picked = { uuid: f.uuid, name: f.name })}>
            <span class="avatar">
              <SkinHead accountId={null} name={f.name} png={friendSkins[f.uuid] ?? null} size={30} />
              <span class="dot" class:on={f.online}></span>
            </span>
            <b>{f.name}</b>
            {#if sentTo(f.uuid)}<em>{t('Invited')}</em>{/if}
            <small>{f.online ? t('Online') : t('Offline')}</small>
          </button>
        {:else}
          <p class="none">{t('No friends match “{q}”.', { q: query.trim() })}</p>
        {/each}
      </div>
    {/if}
  </Modal>
{/if}

<style>
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 14px 0 4px;
    text-align: center;
    color: var(--muted);
    font-size: 13px;
  }
  .empty p {
    margin: 0;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 12px;
    height: 38px;
    border-radius: var(--radius-sm);
    background: var(--surface-2);
    border: 1px solid var(--stroke);
    color: var(--faint);
  }
  .search input {
    flex: 1;
    background: none;
    border: 0;
    outline: 0;
    color: var(--text);
    font: inherit;
    font-size: 13.5px;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin-top: 10px;
    max-height: 320px;
    overflow-y: auto;
  }
  .friend {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 10px;
    border-radius: 10px;
    text-align: left;
  }
  .friend:hover,
  .friend:focus-visible {
    background: rgba(255, 255, 255, 0.06);
  }
  .avatar {
    position: relative;
    display: flex;
  }
  .dot {
    position: absolute;
    right: -2px;
    bottom: -2px;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--faint);
    border: 2px solid var(--bg, #111);
  }
  .dot.on {
    background: #4ade80;
  }
  .friend b {
    font-size: 13.5px;
    font-weight: 600;
  }
  .friend em {
    font-style: normal;
    font-size: 10.5px;
    font-weight: 600;
    padding: 1px 7px;
    border-radius: 999px;
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 14%, transparent);
  }
  .friend small {
    margin-left: auto;
    font-size: 12px;
    color: var(--faint);
  }
  .none {
    margin: 8px 2px;
    font-size: 13px;
    color: var(--faint);
  }
</style>
