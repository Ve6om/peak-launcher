// Friends: sign in with the active Minecraft account, then a heartbeat every
// minute (every 2.5 while Peak is minimized or in the tray) says what you're
// doing and brings back your friends list. Turned on
// by the player from the Friends page; the session lives only in memory, so
// Peak signs in again each time it starts.
import { api } from './api';
import { app, activeAccount, toast, errorText, onQuit } from './state.svelte';
import { playingAt, invite, type JoinInvite } from './invite.svelte';
import { streaming } from './privacy.svelte';
import { t } from './i18n.svelte';
import { view } from './visibility.svelte';

export interface FriendActivity {
  playing: boolean;
  instance?: string | null;
  gameVersion?: string | null;
  pack?: { id: string; name: string | null; version: string | null; versionName: string | null } | null;
  server?: { address: string; name: string } | null;
}

export interface Friend {
  uuid: string;
  name: string;
  since: number;
  online: boolean;
  activity: FriendActivity | null;
  lastSeen: number | null;
}

export interface FriendRequest {
  uuid: string;
  name: string;
  at?: number;
}

/** A friend's "come play": a server to join and/or an instance to copy. */
export interface FriendInvite {
  uuid: string;
  name: string;
  at: number;
  join: FriendActivity | null;
  share: { name: string; gameVersion: string; loader: string; pack: FriendActivity['pack']; files: number; configs?: number } | null;
}

/** An invite this player sent, and the friend's answer so far. */
export interface SentInvite extends FriendInvite {
  /** seen: closed by a launcher from before invites had answers. */
  status: 'waiting' | 'accepted' | 'declined' | 'seen';
  answeredAt: number | null;
}

export interface SocialState {
  me: { uuid: string; name: string; appearOffline: boolean; hideServer: boolean };
  friends: Friend[];
  incoming: FriendRequest[];
  outgoing: FriendRequest[];
  blocked: FriendRequest[];
  invites: FriendInvite[];
  /** Missing from servers before invites had answers. */
  sent?: SentInvite[];
  inviteHours?: number;
}

const KEY = 'peak.friends';
const POLL_MS = 60_000;
// Hidden: nobody is looking at the list, so check less often. The website
// keeps you online for 6 minutes, well past this.
const HIDDEN_POLL_MS = 150_000;

function readOn(): boolean {
  try {
    return localStorage.getItem(KEY) === 'on';
  } catch {
    return false;
  }
}

export const social = $state({
  /** The player turned friends on. */
  on: readOn(),
  status: 'off' as 'off' | 'signing-in' | 'ready' | 'error' | 'no-account',
  error: null as string | null,
  /** Which account the session belongs to. */
  accountId: null as string | null,
  data: null as SocialState | null
});

let token: string | null = null;
let timer: ReturnType<typeof setTimeout> | null = null;
let lastBeat = 0;
// One heartbeat at a time; a change during one sends another right after.
let beating = false;
let again = false;
let lastActivity = '';
let seenOnline: Set<string> | null = null;

/** What the player is doing right now, as friends will see it. */
function activity(): FriendActivity {
  const id = app.running[0];
  const inst = id ? app.instances.find((i) => i.id === id) : null;
  if (!inst) return { playing: false };
  const at = playingAt[inst.id];
  return {
    playing: true,
    instance: inst.pack?.name ?? inst.name,
    gameVersion: inst.gameVersion,
    pack: inst.pack?.projectId
      ? { id: inst.pack.projectId, name: inst.pack.name, version: inst.pack.versionId, versionName: inst.pack.versionNumber }
      : null,
    // Streamer mode never shares the server.
    server: at && !streaming() ? { address: at.address, name: at.name } : null
  };
}

function take(next: SocialState) {
  const online = new Set(next.friends.filter((f) => f.online).map((f) => f.uuid));
  if (seenOnline) {
    for (const f of next.friends) {
      if (online.has(f.uuid) && !seenOnline.has(f.uuid)) toast(t('{name} is online', { name: f.name }));
    }
    const asked = new Set(social.data?.incoming.map((r) => r.uuid) ?? []);
    for (const r of next.incoming) if (!asked.has(r.uuid)) toast(t('{name} sent you a friend request', { name: r.name }));
    const invited = new Map(social.data?.invites?.map((i) => [i.uuid, i.at]) ?? []);
    for (const i of next.invites ?? []) if (invited.get(i.uuid) !== i.at) toast(t('{name} invited you to play', { name: i.name }));
    // Answers to invites this player sent.
    const was = new Map(social.data?.sent?.map((i) => [i.uuid + i.at, i.status]) ?? []);
    for (const i of next.sent ?? []) {
      if (was.get(i.uuid + i.at) !== 'waiting') continue;
      if (i.status === 'accepted') toast(t('{name} accepted your invite', { name: i.name }), 'success');
      else if (i.status === 'declined') toast(t('{name} declined your invite', { name: i.name }));
    }
  }
  seenOnline = online;
  social.data = next;
}

async function call(path: string, body?: unknown): Promise<SocialState | null> {
  if (!token) return null;
  try {
    return await api.socialCall<SocialState>(token, path, body);
  } catch (e) {
    if (errorText(e) === 'signed-out') {
      token = null;
      void signIn();
      return null;
    }
    throw e;
  }
}

async function heartbeat() {
  if (beating) {
    again = true;
    return;
  }
  beating = true;
  try {
    await beat();
  } finally {
    beating = false;
  }
  if (again) {
    again = false;
    void heartbeat();
  }
}

async function beat() {
  const a = activity();
  lastActivity = JSON.stringify(a);
  lastBeat = Date.now();
  if (timer) schedule();
  try {
    const next = await call('heartbeat', { activity: a });
    if (next) take(next);
    if (social.status === 'error') social.status = 'ready';
  } catch (e) {
    // Offline for a bit: keep the last list and try again next time.
    social.error = errorText(e);
  }
}

async function signIn() {
  const account = activeAccount();
  stopTimer();
  if (!account) {
    social.status = 'no-account';
    return;
  }
  social.status = 'signing-in';
  social.error = null;
  social.accountId = account.id;
  try {
    const session = await api.socialSignIn(account.id);
    if (social.accountId !== account.id || !social.on) return;
    token = session.token;
    social.status = 'ready';
    seenOnline = null;
    schedule();
    await heartbeat();
  } catch (e) {
    social.status = 'error';
    const text = errorText(e);
    social.error = text === 'signed-out' ? t('Minecraft didn’t confirm this account. Try again.') : text;
  }
}

// Quitting: friends see you go offline now, not minutes later.
onQuit(async () => {
  if (token) await api.socialCall(token, 'offline').catch(() => {});
});

/** The next heartbeat, sooner while Peak can be seen. */
function schedule() {
  if (timer) clearTimeout(timer);
  timer = setTimeout(() => void heartbeat(), view.shown ? POLL_MS : HIDDEN_POLL_MS);
}

// Coming back to Peak after a while: fresh list now, then every minute again.
$effect.root(() => {
  $effect(() => {
    if (view.shown && timer && Date.now() - lastBeat > POLL_MS) void heartbeat();
  });
});

function stopTimer() {
  if (timer) clearTimeout(timer);
  timer = null;
}

async function signOut() {
  stopTimer();
  const old = token;
  token = null;
  social.data = null;
  social.accountId = null;
  seenOnline = null;
  if (old) await api.socialCall(old, 'logout').catch(() => {});
}

/** Start (or stop) friends for the active account. Called once at startup and when things change. */
export function syncSocial() {
  const account = activeAccount();
  if (!social.on) {
    if (token || social.status !== 'off') void signOut().then(() => (social.status = 'off'));
    return;
  }
  if (!account) {
    void signOut().then(() => (social.status = 'no-account'));
    return;
  }
  if (account.id !== social.accountId) {
    void signOut().then(signIn);
    return;
  }
  // Same account: tell friends straight away when the game starts or stops.
  if (token && JSON.stringify(activity()) !== lastActivity) void heartbeat();
}

export function setFriendsOn(on: boolean) {
  social.on = on;
  try {
    localStorage.setItem(KEY, on ? 'on' : 'off');
  } catch {
    // Private mode: just this session.
  }
  if (!on) social.status = 'off';
  syncSocial();
}

/** Remove everything friends keeps about this player on the server, then turn friends off. */
export async function deleteFriendsData(): Promise<boolean> {
  if (!token) return false;
  try {
    await api.socialCall(token, 'delete-account');
  } catch (e) {
    toast(errorText(e), 'error');
    return false;
  }
  token = null;
  setFriendsOn(false);
  toast(t('Your friends data was deleted'), 'success');
  return true;
}

export function retrySocial() {
  social.accountId = null;
  syncSocial();
}

/** Run a friends action and show the new list, or the reason it didn't work. */
export async function socialAction(path: string, body: Record<string, unknown>): Promise<boolean> {
  try {
    const next = await call(path, body);
    if (next) take(next);
    return true;
  } catch (e) {
    toast(errorText(e), 'error');
    return false;
  }
}

/** Join a friend: the same dialog an invite link opens. */
export function joinFriend(f: Friend) {
  joinActivity(f.activity, { name: f.name, invited: false });
}

function joinActivity(a: FriendActivity | null, from: JoinInvite['from']) {
  if (!a?.server) return;
  const join: JoinInvite = {
    address: a.server.address,
    name: a.server.name,
    gameVersion: a.gameVersion ?? null,
    pack: a.pack?.id ?? null,
    packName: a.pack?.name ?? null,
    version: a.pack?.version ?? null,
    versionName: a.pack?.versionName ?? null,
    from
  };
  invite.current = join;
}

/** The same server, however it was typed ("Play.Example.com:25565" is "play.example.com"). */
export function sameServer(a: string, b: string): boolean {
  const norm = (s: string) => s.trim().toLowerCase().replace(/\.$/, '').replace(/:25565$/, '');
  return norm(a) === norm(b);
}

/** True while this player is in a game on `address`. */
export function onServer(address: string): boolean {
  const me = myJoin();
  return !!me?.server && sameServer(me.server.address, address);
}

/** Friends online right now, for the sidebar badge. */
export const onlineCount = () => social.data?.friends.filter((f) => f.online).length ?? 0;

/** Friends' skins by profile id: undefined while loading, null when there's none. */
export const friendSkins = $state<Record<string, string | null | undefined>>({});

export async function loadFriendSkin(uuid: string) {
  if (friendSkins[uuid] !== undefined) return;
  friendSkins[uuid] = null;
  try {
    friendSkins[uuid] = (await api.playerSkin(uuid))?.png ?? null;
  } catch {
    // Made-up test players and rate limits: the letter avatar is fine.
  }
}

/** What "Join me" sends: the server you're on with the version and modpack it needs. */
export function myJoin(): FriendActivity | null {
  const a = activity();
  return a.playing && a.server ? a : null;
}

/** Send a friend an invite. */
export async function sendInvite(uuid: string, body: { join?: FriendActivity | null; share?: unknown }): Promise<boolean> {
  const ok = await socialAction('invite', { uuid, ...body });
  if (ok) toast(t('Invite sent'), 'success');
  return ok;
}

/** Say yes or no to a friend's invite (the sender sees which). Quiet if it
 *  was already answered, say by joining and then installing from the same one. */
export async function answerInvite(uuid: string, answer: 'accepted' | 'declined') {
  try {
    const next = await call('answer-invite', { uuid, answer });
    if (next) take(next);
  } catch {
    // Already answered, taken back, or run out.
  }
}

/** Take back an invite you sent, or clear one that's been answered. */
export const cancelInvite = (uuid: string) => socialAction('cancel-invite', { uuid });

/** When an invite stops working, from when it was sent. */
export const inviteExpires = (at: number) => at + (social.data?.inviteHours ?? 24) * 3600e3;

/** The waiting invite you sent this friend, if any. */
export const sentTo = (uuid: string) => social.data?.sent?.find((i) => i.uuid === uuid && i.status === 'waiting') ?? null;

/** Accept a "Join me". */
/** Open the join dialog for an invite. It counts as accepted once they join. */
export function joinInvite(i: FriendInvite) {
  joinActivity(i.join, { name: i.name, invited: true, uuid: i.uuid });
}

/** The shared instance open in the "install a friend's instance" dialog. */
export const sharedOpen = $state<{ invite: FriendInvite | null }>({ invite: null });

/** The full list behind a shared instance (only fetched when opened). */
export async function inviteDetails(uuid: string): Promise<{ join: FriendActivity | null; share: unknown } | null> {
  if (!token) return null;
  return api.socialCall(token, 'invite-details', { uuid });
}

/** Friends to the sidebar: requests and invites waiting. */
export const waitingCount = () => (social.data?.incoming.length ?? 0) + (social.data?.invites?.length ?? 0);
