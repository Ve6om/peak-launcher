<script lang="ts">
  // Settings for protected play: when games run walled off from the rest of
  // the computer, and which extra folders they may use.
  import { t } from '$lib/i18n.svelte';
  import { onMount } from 'svelte';
  import { ShieldCheck } from '@lucide/svelte';
  import Switch from './Switch.svelte';
  import ProtectionFolders from './ProtectionFolders.svelte';
  import ProtectionOffConfirm from './ProtectionOffConfirm.svelte';
  import Row from './Row.svelte';
  import Select from './Select.svelte';
  import { api } from '$lib/api';
  import { app, toast, errorText } from '$lib/state.svelte';
  import type { ProtectionFolder, ProtectionInfo, Settings } from '$lib/types';

  let {
    mode = $bindable(),
    folders = $bindable(),
    network = $bindable(),
    newMods = $bindable()
  }: { mode: Settings['protection']; folders: ProtectionFolder[]; network: boolean; newMods: boolean } = $props();

  // Switching off asks first (see ProtectionOffConfirm).
  let confirmOff = $state(false);
  function pickMode(v: string | null) {
    const next = (v ?? 'off') as Settings['protection'];
    if (next === 'off' && mode !== 'off') confirmOff = true;
    else mode = next;
  }

  let info = $state<ProtectionInfo | null>(null);
  let resetting = $state(false);
  let settingUp = $state(false);

  async function setUp() {
    settingUp = true;
    try {
      info = await api.protectionSetup($state.snapshot(folders));
      toast(t('Protected play is ready'), 'success');
    } catch (e) {
      toast(errorText(e), 'error');
    } finally {
      settingUp = false;
    }
  }

  onMount(() => {
    api.protectionInfo().then((i) => (info = i)).catch(() => (info = null));
  });

  const modes = $derived([
    { value: 'off', label: t('None') },
    { value: 'unknown', label: t('Ones with mods from elsewhere') },
    { value: 'on', label: t('All of them') }
  ]);

  const modeHelp: Record<string, string> = {
    off: t('Instances run normally unless you protect one in its Settings tab.'),
    unknown: t('Instances with a mod that isn\'t on Modrinth or CurseForge (from a website, or sent to you by someone) are protected. The rest run normally.'),
    on: t('Every instance is protected, unless you pick Normal in its Settings tab.')
  };

  async function takeBack() {
    resetting = true;
    try {
      info = await api.protectionReset();
      toast(t('Protected play no longer has access to any folders'), 'success');
      // Turned on again later, it needs setting up again.
      api.protectionInfo().then((i) => (info = i)).catch(() => {});
    } catch (e) {
      toast(errorText(e), 'error');
    } finally {
      resetting = false;
    }
  }
</script>

<div class="intro">
  <ShieldCheck size={20} />
  <p>
    {t('A mod can do anything you can do on this computer, so a harmful one could look through your files. Protected play walls the game off: it can open its own instance folder and the game files it needs, and nothing else. Your browser, Discord, documents and Peak\'s saved sign-ins stay out of its reach.')}
  </p>
</div>

{#if info && !info.available}
  <p class="note">{info.note}</p>
{/if}

<div class="rows">
  <Row title={t('Which instances to protect')} desc={modeHelp[mode] ?? ''}>
    <Select small bind:value={() => mode, pickMode} ariaLabel={t('Which instances to protect')} style="width: 250px;" options={modes} />
  </Row>
  {#if mode === 'off'}
    <Row
      title={t('Protect an instance when a mod from elsewhere shows up')}
      desc={t('If a mod that isn\'t on Modrinth or CurseForge appears in an instance (copied into its folder, say), Peak protects that instance from then on and tells you. Instances you set to Normal stay Normal.')}
    >
      <Switch bind:checked={newMods} label={t('Protect an instance when a mod from elsewhere shows up')} />
    </Row>
  {/if}
  <Row title={t('Let protected games go online')} desc={t('Servers, Realms and mods that download things need it. Off keeps protected games completely offline, for single player. Each instance can also pick "Protected, offline" for itself.')}>
    <Switch bind:checked={network} label={t('Let protected games go online')} />
  </Row>
</div>

{#if info?.available && info.needsSetup}
  <div class="setup" class:urgent={mode !== 'off'}>
    <div>
      <b>{t('One more step: a one-time OK from Windows')}</b>
      <p>
        {t('Minecraft runs on Java, and Java needs to see the names of the folders on the way to the game, like C:\\ and C:\\Users. Only Windows can allow that, so it asks you once. Protected games still can\'t open anything in those folders.')}
      </p>
    </div>
    <button class="btn primary" disabled={settingUp} onclick={setUp}>{settingUp ? t('Waiting for Windows…') : t('Set up')}</button>
  </div>
{/if}

<p class="sub limits">
  {t('Sound, controllers and screenshots work as normal. Each instance picks its own level in its Settings tab, and the shield on its page shows the one it plays at.')}
  {t('If a protected game is kept out of a folder a mod needs, Peak offers to let that instance use it, right on the instance\'s page.')}
  {t('It doesn\'t make an untrusted mod safe: while you play, mods can still use your Minecraft sign-in and, with Internet on, reach the internet. Only add mods from people you trust.')}
</p>

<h4 class="minor">{t('Extra folders')}</h4>
<p class="sub">{t('Folders every protected instance may use. You rarely need to add one here: when a protected game is kept out of a folder, its page offers to allow it for that instance only.')}</p>
<ProtectionFolders bind:folders />

{#if info?.available && (info.folders > 0 || info.setUp)}
  <h4 class="minor">{t('Folder access')}</h4>
  <div class="rows">
    <Row
      title={info.folders === 1 ? t('Given to {n} folder', { n: info.folders }) : t('Given to {n} folders', { n: info.folders })}
      desc={info.setUp
        ? t('Peak gives protected games access to the folders they need the first time they start. Taking it back is tidy if you stop using protected play. Windows asks once more, to undo its one-time OK.')
        : t('Peak gives protected games access to the folders they need the first time they start. Taking it back is tidy if you stop using protected play; it\'s given again next time.')}
    >
      <button class="btn ghost" disabled={resetting || app.running.length > 0} onclick={takeBack}>{t('Take it back')}</button>
    </Row>
  </div>
{/if}

{#if confirmOff}
  <ProtectionOffConfirm
    onconfirm={() => {
      mode = 'off';
      confirmOff = false;
    }}
    oncancel={() => (confirmOff = false)}
  />
{/if}

<style>
  .intro {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    margin-bottom: 14px;
    color: var(--muted);
    font-size: 13px;
    line-height: 1.55;
  }
  .intro :global(svg) {
    flex-shrink: 0;
    margin-top: 2px;
    color: var(--accent);
  }
  .intro p {
    margin: 0;
  }
  .setup {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 12px 14px;
    margin: 12px 0 0;
    border-radius: 10px;
    border: 1px solid var(--stroke);
    font-size: 13px;
    line-height: 1.5;
  }
  .setup.urgent {
    border-color: color-mix(in srgb, var(--accent) 55%, transparent);
    background: color-mix(in srgb, var(--accent) 8%, transparent);
  }
  .setup p {
    margin: 4px 0 0;
    color: var(--muted);
  }
  .setup .btn {
    flex-shrink: 0;
  }
  .limits {
    margin-top: 12px;
  }
  .note {
    padding: 10px 12px;
    border-radius: 10px;
    background: color-mix(in srgb, var(--accent) 10%, transparent);
    margin: 0 0 12px;
  }
  .minor {
    margin: 22px 0 6px;
  }
  .btn :global(svg) {
    vertical-align: -3px;
  }
</style>
