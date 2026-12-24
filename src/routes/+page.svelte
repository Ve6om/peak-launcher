<script lang="ts">
  import { t } from '$lib/i18n.svelte';
  import { onMount } from 'svelte';
  import { watchVisibility, watchMemory } from '$lib/visibility.svelte';
  import { fade } from 'svelte/transition';
  import Background from '$lib/components/Background.svelte';
  import TitleBar from '$lib/components/TitleBar.svelte';
  import Sidebar from '$lib/components/Sidebar.svelte';
  import Toasts from '$lib/components/Toasts.svelte';
  import DemoPrompt from '$lib/components/DemoPrompt.svelte';
  import { isDemo } from '$lib/demo.svelte';
  import CreateInstance from '$lib/components/CreateInstance.svelte';
  import InstanceMenu from '$lib/components/InstanceMenu.svelte';
  import DeleteDialog from '$lib/components/DeleteDialog.svelte';
  import ImportDialog from '$lib/components/ImportDialog.svelte';
  import ExportDialog from '$lib/components/ExportDialog.svelte';
  import OptimizeDialog from '$lib/components/OptimizeDialog.svelte';
  import Modal from '$lib/components/Modal.svelte';
  import PackVersionPanel from '$lib/components/PackVersionPanel.svelte';
  import CrashDialog from '$lib/components/CrashDialog.svelte';
  import ModSearchDialog from '$lib/components/ModSearchDialog.svelte';
  import GroupDialog from '$lib/components/GroupDialog.svelte';
  import ShareWithFriendDialog from '$lib/components/ShareWithFriendDialog.svelte';
  import JoinInviteDialog from '$lib/components/JoinInviteDialog.svelte';
  import { invite } from '$lib/invite.svelte';
  import ProjectModal from '$lib/components/ProjectModal.svelte';
  import { modpackLink } from '$lib/discover.svelte';
  import JavaChoicePrompt from '$lib/components/JavaChoicePrompt.svelte';
  import ServerPackDialog from '$lib/components/ServerPackDialog.svelte';
  import DependencyDialog from '$lib/components/DependencyDialog.svelte';
  import ManualDownloads from '$lib/components/ManualDownloads.svelte';
  import CloseDialog from '$lib/components/CloseDialog.svelte';
  import UpdateDialog from '$lib/components/UpdateDialog.svelte';
  import MenuEntryOffer from '$lib/components/MenuEntryOffer.svelte';
  import PackUpdatePrompt from '$lib/components/PackUpdatePrompt.svelte';
  import ManualPackDialog from '$lib/components/ManualPackDialog.svelte';
  import { updates, startUpdateChecks } from '$lib/updates.svelte';
  import Logo from '$lib/components/Logo.svelte';
  import Home from '$lib/views/Home.svelte';
  import Library from '$lib/views/Library.svelte';
  import InstanceView from '$lib/views/InstanceView.svelte';
  import Accounts from '$lib/views/Accounts.svelte';
  import Screenshots from '$lib/views/Screenshots.svelte';
  import Servers from '$lib/views/Servers.svelte';
  import Browse from '$lib/views/Browse.svelte';
  import Settings from '$lib/views/Settings.svelte';
  import Friends from '$lib/views/Friends.svelte';
  import { syncSocial, social } from '$lib/social.svelte';
  import { playingAt } from '$lib/invite.svelte';
  import { streaming } from '$lib/privacy.svelte';
  import { activeAccount } from '$lib/state.svelte';
  import { untrack } from 'svelte';
  import ConsoleWindow from '$lib/views/ConsoleWindow.svelte';
  import { app, init, toast, errorText, pending } from '$lib/state.svelte';
  import type { Instance } from '$lib/types';
  import { language } from '$lib/i18n.svelte';

  // Pop-out console windows load this same page with an instance id.
  const consoleFor: string | null =
    (window as unknown as { __PEAK_CONSOLE__?: string }).__PEAK_CONSOLE__ ?? new URLSearchParams(location.search).get('console');

  onMount(() => {
    if (consoleFor) return;
    watchVisibility();
    watchMemory(() => app.running.length > 0);
    init().catch((e) => toast(`Startup failed: ${errorText(e)}`, 'error'));
    startUpdateChecks();
  });

  // Hide the browser's own right-click menu (Back, Refresh, Inspect…) so the
  // launcher feels like a native app. Text fields keep it for copy/paste, and
  // in development builds Shift+right-click still opens it for Inspect.
  function blockNativeMenu(e: MouseEvent) {
    if (consoleFor) return; // the console window handles its own
    const t = e.target as HTMLElement | null;
    const editable = t?.closest('input, textarea, [contenteditable="true"]');
    const selecting = !!window.getSelection()?.toString();
    const devInspect = app.info?.devBuild && e.shiftKey;
    if (!editable && !selecting && !devInspect) e.preventDefault();
  }

  // Friends: sign in (or out) when the account changes, and tell friends
  // straight away when a game starts or stops.
  $effect(() => {
    if (!app.ready || consoleFor) return;
    void [social.on, activeAccount()?.id, app.running.join(), JSON.stringify(playingAt), streaming()];
    untrack(syncSocial);
  });

  // Dialogs about one thing get the last one they were opened for,
  // not app.x itself: closing sets app.x to null, but the dialog stays up
  // for its fade-out and would be handed null in the meantime.
  function lastOf<T>(get: () => T | null) {
    let last = $state<T | null>(null);
    $effect.pre(() => {
      const v = get();
      if (v) last = v;
    });
    return {
      get value() {
        return last;
      }
    };
  }
  const exporting = lastOf(() => app.exporting);
  const serverPack = lastOf(() => app.serverPack);
  const optimizing = lastOf(() => app.optimizing);
  const sharing = lastOf(() => app.sharing);
  const grouping = lastOf(() => app.grouping);
  const packVersionFor = lastOf(() => app.packVersionFor);
  const linkedPack = lastOf(() => modpackLink.current);

  // Installing the pack from a link opens its instance: the dialog is done,
  // also when the file had to be downloaded by hand first.
  $effect(() => {
    app.view;
    app.selectedId;
    untrack(() => (modpackLink.current = null));
  });

  let main = $state<HTMLElement>();
  // Scroll back to the top when switching pages.
  $effect(() => {
    app.view;
    app.selectedId;
    main?.scrollTo({ top: 0 });
  });
</script>

<svelte:window oncontextmenu={blockNativeMenu} />

{#if consoleFor}
  <ConsoleWindow instanceId={consoleFor} />
{:else}

<Background />

<div class="shell">
  <TitleBar />
  {#if app.ready}
    <!-- Built again when the language changes, so text worked out up front follows it. -->
    {#key language()}
    <div class="body" in:fade={{ duration: 300 }}>
      <Sidebar />
      <main bind:this={main}>
        {#key app.view + (app.view === 'instance' ? app.selectedId : '')}
          <div class="view" in:fade={{ duration: 220 }}>
            {#if app.view === 'home'}
              <Home />
            {:else if app.view === 'library'}
              <Library />
            {:else if app.view === 'instance'}
              <InstanceView />
            {:else if app.view === 'browse'}
              <Browse />
            {:else if app.view === 'servers'}
              <Servers />
            {:else if app.view === 'friends'}
              <Friends />
            {:else if app.view === 'accounts'}
              <Accounts />
            {:else if app.view === 'screenshots'}
              <Screenshots />
            {:else if app.view === 'settings'}
              <Settings />
            {/if}
          </div>
        {/key}
      </main>
    </div>
    {/key}
  {:else}
    <div class="splash"><Logo size={56} /></div>
  {/if}
</div>

{#if app.creating}
  <CreateInstance />
{/if}
<InstanceMenu />
<DeleteDialog />
{#if app.importing}
  <ImportDialog />
{/if}
{#if app.exporting && exporting.value}
  <ExportDialog inst={exporting.value} />
{/if}
{#if app.serverPack && serverPack.value}
  <ServerPackDialog inst={serverPack.value} />
{/if}
{#if app.javaPrompt}
  <JavaChoicePrompt />
{/if}
{#if app.optimizing && optimizing.value}
  <OptimizeDialog inst={optimizing.value} onclose={() => (app.optimizing = null)} />
{/if}
{#if invite.current}
  <JoinInviteDialog />
{/if}
{#if app.ready && modpackLink.current && linkedPack.value}
  {#key linkedPack.value}
    <ProjectModal
      projectId={linkedPack.value.id}
      wantedVersion={linkedPack.value.version}
      fromLink
      instanceId=""
      kind="modpack"
      onclose={() => (modpackLink.current = null)}
      oninstalled={() => {}}
    />
  {/key}
{/if}
{#if app.sharing && sharing.value}
  <ShareWithFriendDialog inst={sharing.value} onclose={() => (app.sharing = null)} />
{/if}
{#if app.grouping && grouping.value}
  <GroupDialog inst={grouping.value} onclose={() => (app.grouping = null)} />
{/if}
{#if app.modSearchFor}
  {#key app.modSearchFor}
    <ModSearchDialog instanceId={app.modSearchFor.instanceId} guess={app.modSearchFor.guess} onclose={() => (app.modSearchFor = null)} />
  {/key}
{/if}
{#if app.crash}
  <CrashDialog instanceId={app.crash.instanceId} diagnosis={app.crash.diagnosis} onclose={() => (app.crash = null)} />
{/if}
{#if app.packVersionFor && packVersionFor.value}
  {@const inst = packVersionFor.value}
  <Modal title={t('Modpack version')} subtitle={inst.name} width={600} onclose={() => (app.packVersionFor = null)}>
    <PackVersionPanel {inst} plain onchanged={() => (app.packVersionFor = null)} />
  </Modal>
{/if}
{#if pending.plan}
  <DependencyDialog />
{/if}
{#if app.closePrompt}
  <CloseDialog />
{/if}
{#if updates.open && updates.available}
  <UpdateDialog />
{/if}
{#if app.manualFor}
  {#key app.manualFor}
    <ManualDownloads instanceId={app.manualFor} />
  {/key}
{/if}
{#if app.ready}
  <MenuEntryOffer />
  <PackUpdatePrompt />
  <ManualPackDialog />
{/if}
<Toasts />
{#if isDemo}<DemoPrompt />{/if}
{/if}

<style>
  .shell {
    position: relative;
    z-index: 1;
    height: 100vh;
    display: flex;
    flex-direction: column;
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
    gap: 12px;
    padding: 0 12px 12px;
  }
  main {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    padding: 18px 26px 40px;
    border-radius: var(--radius);
  }
  .view {
    max-width: 1280px;
    margin: 0 auto;
  }
  .splash {
    flex: 1;
    display: grid;
    place-items: center;
    animation: breathe 1.6s ease-in-out infinite;
  }
  @keyframes breathe {
    50% {
      opacity: 0.5;
      transform: scale(0.96);
    }
  }
</style>
