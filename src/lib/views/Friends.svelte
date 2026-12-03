<script lang="ts">
  import { t } from '$lib/i18n.svelte';
  // Friends: who's online, what they're playing, and a Join button when
  // they're on a server. Signing in uses the active Minecraft account.
  import { UserPlus, UsersRound, Check, X, Ban, UserMinus, LogIn, RefreshCw, Gamepad2, Clock, ShieldCheck, Send, Server, Package } from '@lucide/svelte';
  import InviteFriendDialog from '$lib/components/InviteFriendDialog.svelte';
  import SharedInstanceDialog from '$lib/components/SharedInstanceDialog.svelte';
  import { app, go, activeAccount, toast } from '$lib/state.svelte';
  import { streaming, shownAddress } from '$lib/privacy.svelte';
  import SkinHead from '$lib/components/SkinHead.svelte';
  import Switch from '$lib/components/Switch.svelte';
  import { social, setFriendsOn, deleteFriendsData, retrySocial, socialAction, joinFriend, onServer, friendSkins, loadFriendSkin, joinInvite, answerInvite, cancelInvite, inviteExpires, sentTo, sharedOpen, type Friend, type FriendInvite, type SentInvite } from '$lib/social.svelte';

  let name = $state('');
  let adding = $state(false);
  let confirming = $state<{ uuid: string; kind: 'remove' | 'block' } | null>(null);
  let inviting = $state<{ uuid: string; name: string } | null>(null);

  const data = $derived(social.data);
  const online = $derived(data?.friends.filter((f) => f.online) ?? []);
  const offline = $derived(data?.friends.filter((f) => !f.online) ?? []);
  const account = $derived(activeAccount());

  $effect(() => {
    for (const p of [...(data?.friends ?? []), ...(data?.incoming ?? []), ...(data?.invites ?? []), ...(data?.sent ?? [])]) loadFriendSkin(p.uuid);
  });

  async function add() {
    const n = name.trim();
    if (!n || adding) return;
    adding = true;
    if (await socialAction('request', { name: n })) name = '';
    adding = false;
  }

  async function confirm(uuid: string, kind: 'remove' | 'block') {
    if (confirming?.uuid !== uuid || confirming.kind !== kind) {
      confirming = { uuid, kind };
      // Not clicked again: back to normal after a few seconds.
      setTimeout(() => {
        if (confirming?.uuid === uuid && confirming.kind === kind) confirming = null;
      }, 3000);
      return;
    }
    confirming = null;
    await socialAction(kind, { uuid });
  }

  let deleting = $state(false);
  async function removeData() {
    if (!deleting) {
      deleting = true;
      setTimeout(() => (deleting = false), 4000);
      return;
    }
    deleting = false;
    await deleteFriendsData();
  }

  // Times on invites ("3 h left", "5 min ago") move on while the page is open.
  let now = $state(Date.now());
  $effect(() => {
    const id = setInterval(() => (now = Date.now()), 30_000);
    return () => clearInterval(id);
  });

  function left(at: number): string {
    const m = Math.max(1, Math.round((inviteExpires(at) - now) / 60_000));
    return m < 60 ? t('{n} min left', { n: m }) : t('{n} h left', { n: Math.round(m / 60) });
  }

  function since(at: number): string {
    const m = Math.round((now - at) / 60_000);
    if (m < 1) return t('Just now');
    return m < 60 ? t('{n} min ago', { n: m }) : t('{n} h ago', { n: Math.round(m / 60) });
  }

  const serverLabel = (inv: FriendInvite) => (inv.join?.server ? (streaming() ? shownAddress(inv.join.server.address) : inv.join.server.name || inv.join.server.address) : '');

  /** What a sent invite asks for, in a few words. */
  function sentWhat(inv: SentInvite): string {
    return [inv.join?.server ? t('Join {server}', { server: serverLabel(inv) }) : '', inv.share ? t('A copy of {name}', { name: inv.share.name }) : ''].filter(Boolean).join(' + ');
  }

  const STATUS: Record<SentInvite['status'], () => string> = {
    waiting: () => t('Waiting for an answer'),
    accepted: () => t('Accepted'),
    declined: () => t('Declined'),
    seen: () => t('Seen')
  };

  const loaderName = (l: string) => ({ vanilla: 'Vanilla', fabric: 'Fabric', quilt: 'Quilt', forge: 'Forge', neoforge: 'NeoForge' })[l] ?? l;

  function ago(ms: number | null): string {
    if (!ms) return t('Offline');
    const m = Math.max(1, Math.round((Date.now() - ms) / 60_000));
    if (m < 60) return t('Last seen {n} min ago', { n: m });
    const h = Math.round(m / 60);
    if (h < 48) return t('Last seen {n} h ago', { n: h });
    return t('Last seen {n} days ago', { n: Math.round(h / 24) });
  }

  function status(f: Friend): string {
    const a = f.activity;
    if (!f.online) return ago(f.lastSeen);
    if (!a?.playing) return t('In the launcher');
    const what = [a.instance, a.gameVersion].filter(Boolean).join(' · ');
    return a.server ? t('Playing {what} on {server}', { what, server: streaming() ? shownAddress(a.server.address) : a.server.name }) : t('Playing {what}', { what });
  }
</script>

<div class="page">
  <header>
    <div>
      <h1>{t('Friends')}</h1>
      <p>{t('See who\'s online and what they\'re playing, and join them in one click.')}</p>
    </div>
    {#if social.status === 'ready' && data}
      <div class="me">
        <span class="dot" class:on={!data.me.appearOffline}></span>
        {data.me.appearOffline ? t('Appearing offline') : t('Online')}
      </div>
    {/if}
  </header>

  {#if !social.on}
    <section class="intro glass rise">
      <UsersRound size={30} />
      <h2>{t('Play with your friends')}</h2>
      <p>
        {t('Friends sign in with their Minecraft account, so there\'s nothing new to sign up for. Peak only asks Mojang to confirm it\'s you: your sign-in never leaves Mojang.')}
      </p>
      <ul>
        <li><Check size={14} /> {t('See when friends come online and what they\'re playing')}</li>
        <li><Check size={14} /> {t('Join the server they\'re on, with their modpack')}</li>
        <li><Check size={14} /> {t('Appear offline or hide your server whenever you like')}</li>
      </ul>
      {#if account?.kind === 'microsoft' || app.info?.devBuild}
        <button class="btn primary lg" onclick={() => setFriendsOn(true)}><UsersRound size={17} /> {t('Turn on friends')}</button>
      {:else}
        <button class="btn primary lg" onclick={() => go('accounts')}><LogIn size={17} /> {t('Add a Microsoft account first')}</button>
      {/if}
    </section>
  {:else if social.status === 'no-account'}
    <div class="empty glass">
      <LogIn size={26} />
      <h3>{t('No account to sign in with')}</h3>
      <p>{t('Add the Microsoft account you play Minecraft with.')}</p>
      <button class="btn primary" onclick={() => go('accounts')}>{t('Go to Accounts')}</button>
    </div>
  {:else if social.status === 'error' && !data}
    <div class="empty glass">
      <X size={26} />
      <h3>{t('Couldn\'t sign in to friends')}</h3>
      <p>{social.error}</p>
      <button class="btn" onclick={retrySocial}><RefreshCw size={15} /> {t('Try again')}</button>
    </div>
  {:else if !data}
    <div class="empty glass">
      <RefreshCw size={24} class="spin" />
      <p>{t('Signing in with {name}…', { name: account ? (streaming() ? t('your account') : account.username) : '' })}</p>
    </div>
  {:else}
    <form class="add glass" onsubmit={(e) => (e.preventDefault(), add())}>
      <UserPlus size={18} />
      <input class="input" bind:value={name} placeholder={t('Add a friend by Minecraft name')} maxlength="16" spellcheck="false" autocomplete="off" />
      <button class="btn primary" disabled={!name.trim() || adding}>{t('Send request')}</button>
    </form>

    {#if data.invites?.length}
      <section>
        <span class="label">{t('Invites')}</span>
        <div class="list">
          {#each data.invites as inv (inv.uuid + inv.at)}
            <div class="row glass invite">
              <SkinHead accountId={null} name={inv.name} png={friendSkins[inv.uuid] ?? null} size={38} />
              <div class="text">
                <b>{inv.name}</b>
                {#if inv.join?.server}
                  <span><Server size={12} /> {t('Wants you to join {server}', { server: serverLabel(inv) })}</span>
                {/if}
                {#if inv.share}
                  <span>
                    <Package size={12} /> {t('Shared {name}', { name: inv.share.name })} · {loaderName(inv.share.loader)} {inv.share.gameVersion} · {inv.share.files === 1 ? t('1 file') : t('{n} files', { n: inv.share.files })}{#if inv.share.configs}{' · '}{t('with settings')}{/if}
                  </span>
                {/if}
                <span class="when"><Clock size={11} /> {since(inv.at)} · {left(inv.at)}</span>
              </div>
              {#if inv.join?.server}
                <button class="btn primary" onclick={() => joinInvite(inv)}>{t('Join')}</button>
              {/if}
              {#if inv.share}
                <button class="btn" class:primary={!inv.join?.server} onclick={() => (sharedOpen.invite = inv)}>{t('See instance')}</button>
              {/if}
              <button class="btn" onclick={() => answerInvite(inv.uuid, 'declined')}>{t('Decline')}</button>
            </div>
          {/each}
        </div>
      </section>
    {/if}

    {#if data.sent?.length}
      <section>
        <span class="label">{t('Sent invites')}</span>
        <div class="list">
          {#each data.sent as inv (inv.uuid + inv.at)}
            <div class="row glass invite sent">
              <SkinHead accountId={null} name={inv.name} png={friendSkins[inv.uuid] ?? null} size={34} />
              <div class="text">
                <b>{inv.name}</b>
                <span>
                  {#if inv.join?.server}<Server size={12} />{:else}<Package size={12} />{/if}
                  {sentWhat(inv)}
                </span>
              </div>
              <span class="state {inv.status}" title={inv.status === 'waiting' ? left(inv.at) : ''}>
                {#if inv.status === 'accepted'}<Check size={13} />{:else if inv.status === 'declined'}<X size={13} />{:else if inv.status === 'waiting'}<Clock size={13} />{/if}
                {STATUS[inv.status]()}
                <small>{since(inv.answeredAt ?? inv.at)}</small>
              </span>
              {#if inv.status === 'waiting'}
                <button class="btn ghost" onclick={() => cancelInvite(inv.uuid)}>{t('Cancel')}</button>
              {:else}
                <button class="btn ghost icon" title={t('Clear')} aria-label={t('Clear')} onclick={() => cancelInvite(inv.uuid)}><X size={15} /></button>
              {/if}
            </div>
          {/each}
        </div>
      </section>
    {/if}

    {#if data.incoming.length}
      <section>
        <span class="label">{t('Friend requests')}</span>
        <div class="list">
          {#each data.incoming as r (r.uuid)}
            <div class="row glass request">
              <SkinHead accountId={null} name={r.name} png={friendSkins[r.uuid] ?? null} size={38} />
              <div class="text"><b>{r.name}</b><span>{t('Wants to be friends')}</span></div>
              <button class="btn primary" onclick={() => socialAction('accept', { uuid: r.uuid })}><Check size={15} /> {t('Accept')}</button>
              <button class="btn" onclick={() => socialAction('decline', { uuid: r.uuid })}>{t('Decline')}</button>
              <button class="btn ghost icon" class:warn={confirming?.uuid === r.uuid} title={confirming?.uuid === r.uuid ? t('Click again to block') : t('Block')} aria-label={t('Block')} onclick={() => confirm(r.uuid, 'block')}><Ban size={15} /></button>
            </div>
          {/each}
        </div>
      </section>
    {/if}

    <section>
      <span class="label">{t('Online')} · {online.length}</span>
      <div class="list">
        {#each online as f, i (f.uuid)}
          {@render friend(f, i)}
        {:else}
          <p class="quiet">{data.friends.length ? t('None of your friends are online right now.') : t('No friends yet. Add someone by their Minecraft name above.')}</p>
        {/each}
      </div>
    </section>

    {#if offline.length}
      <section>
        <span class="label">{t('Offline')} · {offline.length}</span>
        <div class="list">
          {#each offline as f, i (f.uuid)}
            {@render friend(f, i)}
          {/each}
        </div>
      </section>
    {/if}

    {#if data.outgoing.length}
      <section>
        <span class="label">{t('Sent requests')}</span>
        <div class="list">
          {#each data.outgoing as r (r.uuid)}
            <div class="row glass small">
              <Clock size={16} />
              <div class="text"><b>{r.name}</b></div>
              <button class="btn ghost" onclick={() => socialAction('cancel', { uuid: r.uuid })}>{t('Cancel')}</button>
            </div>
          {/each}
        </div>
      </section>
    {/if}

    <section class="privacy glass">
      <div class="privacy-head"><ShieldCheck size={18} /> <b>{t('Privacy')}</b></div>
      <div class="setting">
        <div><b>{t('Appear offline')}</b><span>{t('Friends see you as offline. You still see them.')}</span></div>
        <Switch checked={data.me.appearOffline} onchange={(on: boolean) => socialAction('settings', { appearOffline: on })} label={t('Appear offline')} />
      </div>
      <div class="setting">
        <div>
          <b>{t('Hide the server I\'m on')}</b>
          <span>{t('Friends see what you\'re playing but not where, and can\'t join you.')}{streaming() ? ' ' + t('Streamer mode is on, so it\'s hidden anyway.') : ''}</span>
        </div>
        <Switch checked={data.me.hideServer} onchange={(on: boolean) => socialAction('settings', { hideServer: on })} label={t('Hide the server I\'m on')} />
      </div>
      {#if data.blocked.length}
        <div class="blocked">
          <span>{t('Blocked')}</span>
          {#each data.blocked as b (b.uuid)}
            <button class="chip" title={t('Unblock')} onclick={() => socialAction('unblock', { uuid: b.uuid })}>{b.name} <X size={12} /></button>
          {/each}
        </div>
      {/if}
      <div class="leave">
        <button class="btn ghost off" onclick={() => setFriendsOn(false)}>{t('Turn off friends')}</button>
        <button class="btn ghost off" class:warn={deleting} onclick={removeData}>{deleting ? t('Click again to delete') : t('Delete my friends data')}</button>
      </div>
      <p class="fine">{t("Turning friends off keeps your friends list for next time. Deleting removes your list, requests, invites and status from Peak Launcher's server, and turns friends off.")}</p>
    </section>
  {/if}
</div>

{#if inviting}
  <InviteFriendDialog friend={inviting} instance={app.running[0] ?? null} onclose={() => (inviting = null)} />
{/if}

{#if sharedOpen.invite}
  <SharedInstanceDialog />
{/if}

{#snippet friend(f: Friend, i: number)}
  <div class="row glass rise" class:offline={!f.online} style:animation-delay="{Math.min(i, 10) * 30}ms">
    <span class="avatar">
      <SkinHead accountId={null} name={f.name} png={friendSkins[f.uuid] ?? null} size={40} />
      <span class="dot" class:on={f.online} class:playing={f.activity?.playing}></span>
    </span>
    <div class="text">
      <b>{f.name}{#if sentTo(f.uuid)}<em class="tag">{t('Invited')}</em>{/if}</b>
      <span>
        {#if f.activity?.playing}<Gamepad2 size={12} />{/if}
        {status(f)}
      </span>
    </div>
    {#if f.online && f.activity?.server}
      {#if onServer(f.activity.server.address)}
        <span class="together">{t('Playing together')}</span>
      {:else}
        <button class="btn primary" onclick={() => joinFriend(f)}>{t('Join')}</button>
      {/if}
    {/if}
    <!-- Inviting is about the game you're in. Not playing: greyed out (still
         clickable, so it can say why), and sharing lives on each instance. -->
    <button
      class="btn ghost icon"
      class:sent={!!sentTo(f.uuid)}
      class:dim={!app.running.length}
      aria-disabled={!app.running.length}
      title={!app.running.length ? t('Start an instance to invite') : sentTo(f.uuid) ? t('Invite again') : t('Invite')}
      aria-label={t('Invite')}
      onclick={() => {
        if (!app.running.length) toast(t('Start an instance to invite {name}. To share one without playing, right-click it and choose Share with a friend.', { name: f.name }));
        else inviting = { uuid: f.uuid, name: f.name };
      }}><Send size={15} /></button>
    <button class="btn ghost icon" class:warn={confirming?.uuid === f.uuid && confirming.kind === 'remove'} title={confirming?.uuid === f.uuid && confirming.kind === 'remove' ? t('Click again to remove') : t('Remove friend')} aria-label={t('Remove friend')} onclick={() => confirm(f.uuid, 'remove')}><UserMinus size={15} /></button>
    <button class="btn ghost icon" class:warn={confirming?.uuid === f.uuid && confirming.kind === 'block'} title={confirming?.uuid === f.uuid && confirming.kind === 'block' ? t('Click again to block') : t('Block')} aria-label={t('Block')} onclick={() => confirm(f.uuid, 'block')}><Ban size={15} /></button>
  </div>
{/snippet}

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: 20px;
    max-width: 860px;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: flex-end;
    gap: 16px;
  }
  h1 {
    font-size: 28px;
    font-weight: 720;
  }
  header p {
    margin: 4px 0 0;
    color: var(--muted);
  }
  .me {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    color: var(--muted);
  }
  .dot {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--faint);
    flex-shrink: 0;
  }
  .dot.on {
    background: #34d399;
  }
  .dot.on.playing {
    background: var(--accent);
  }
  .intro {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
    padding: 28px 30px;
    color: var(--accent);
  }
  .intro h2 {
    color: var(--text);
    font-size: 20px;
    margin: 4px 0 0;
  }
  .intro p {
    margin: 0;
    color: var(--muted);
    line-height: 1.55;
    max-width: 620px;
  }
  .intro ul {
    list-style: none;
    padding: 0;
    margin: 4px 0 10px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    color: var(--text);
    font-size: 13.5px;
  }
  .intro li {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .intro li :global(svg) {
    color: #34d399;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 44px;
    color: var(--faint);
    text-align: center;
  }
  .empty h3 {
    color: var(--text);
    font-size: 16px;
    margin-top: 4px;
  }
  .empty p {
    margin: 0 0 6px;
    font-size: 13px;
  }
  .add {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 10px 10px 16px;
    color: var(--faint);
  }
  .add .input {
    flex: 1;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px 10px 14px;
  }
  .invite .text {
    gap: 2px;
  }
  .when {
    font-size: 11.5px;
    color: var(--faint);
  }
  .state {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 12.5px;
    font-weight: 560;
    color: var(--muted);
    white-space: nowrap;
  }
  .state small {
    font-weight: 400;
    color: var(--faint);
  }
  .state.accepted {
    color: var(--accent);
  }
  .state.declined {
    color: #fca5a5;
  }
  .tag {
    font-style: normal;
    margin-left: 8px;
    padding: 1px 7px;
    border-radius: 999px;
    font-size: 10.5px;
    font-weight: 600;
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    vertical-align: 1px;
  }
  .icon.dim {
    opacity: 0.4;
  }
  .icon.sent {
    color: var(--accent);
  }
  .together {
    font-size: 12.5px;
    font-weight: 560;
    color: var(--accent);
    padding: 0 6px;
    white-space: nowrap;
  }
  .row.small {
    padding: 6px 10px 6px 16px;
    color: var(--faint);
  }
  .row.offline .avatar {
    opacity: 0.55;
    filter: grayscale(0.6);
  }
  .row.invite {
    border-color: color-mix(in srgb, #34d399 35%, transparent);
  }
  .row.request {
    border-color: color-mix(in srgb, var(--accent) 35%, transparent);
  }
  .avatar {
    position: relative;
    display: inline-flex;
  }
  .avatar .dot {
    position: absolute;
    right: -3px;
    bottom: -3px;
    width: 12px;
    height: 12px;
    border: 2.5px solid var(--surface);
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .text b {
    font-size: 14.5px;
    font-weight: 620;
  }
  .text span {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: 12.5px;
    color: var(--faint);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .row:not(.offline) .text span {
    color: var(--muted);
  }
  .quiet {
    margin: 0;
    padding: 4px 2px;
    color: var(--faint);
    font-size: 13px;
  }
  .warn {
    color: #fca5a5;
    background: rgba(239, 68, 68, 0.14);
  }
  .privacy {
    padding: 16px 18px;
    gap: 14px;
  }
  .privacy-head {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--accent);
  }
  .privacy-head b {
    color: var(--text);
  }
  .setting {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }
  .setting div {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .setting b {
    font-size: 13.5px;
    font-weight: 600;
  }
  .setting span {
    font-size: 12.5px;
    color: var(--faint);
  }
  .blocked {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    color: var(--faint);
  }
  .blocked .chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    cursor: pointer;
  }
  .leave {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .off {
    color: var(--faint);
  }
  .off.warn {
    color: #fca5a5;
  }
  .fine {
    margin: 2px 0 0;
    font-size: 12px;
    color: var(--faint);
  }
</style>
