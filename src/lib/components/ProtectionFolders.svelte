<script lang="ts">
  // Folders protected games may use besides their own, each either only
  // opened or also changed. Most get here from the instance page, which
  // offers the folders a protected game was kept out of.
  import { t } from '$lib/i18n.svelte';
  import { FolderPlus, X } from '@lucide/svelte';
  import Select from './Select.svelte';
  import { api } from '$lib/api';
  import { shownPath } from '$lib/privacy.svelte';
  import type { ProtectionFolder } from '$lib/types';

  let { folders = $bindable() }: { folders: ProtectionFolder[] } = $props();

  const has = (path: string | null) => !!path && folders.some((f) => f.path === path);

  function add(path: string | null, write = false) {
    if (!path || has(path)) return;
    folders = [...folders, { path, write }];
  }

  async function pick() {
    add(await api.pickFolder(t('Choose a folder protected games may use')));
  }
</script>

{#if folders.length}
  <ul class="folders">
    {#each folders as f (f.path)}
      <li>
        <span class="path mono" title={shownPath(f.path)}>{shownPath(f.path)}</span>
        <Select
          small
          bind:value={() => (f.write ? 'write' : 'read'), (v) => (folders = folders.map((x) => (x.path === f.path ? { ...x, write: v === 'write' } : x)))}
          ariaLabel={t('What the game may do there')}
          style="width: 170px;"
          options={[
            { value: 'read', label: t('Open files') },
            { value: 'write', label: t('Open and change files') }
          ]}
        />
        <button class="btn ghost icon" aria-label={t('Remove')} title={t('Remove')} onclick={() => (folders = folders.filter((x) => x.path !== f.path))}><X size={15} /></button>
      </li>
    {/each}
  </ul>
{/if}
<div class="add">
  <button class="btn" onclick={pick}><FolderPlus size={15} /> {t('Add a folder')}</button>
</div>

<style>
  .folders {
    list-style: none;
    padding: 0;
    margin: 8px 0 10px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .folders li {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .folders .path {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12.5px;
  }
  .add {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .add :global(svg) {
    vertical-align: -3px;
  }
</style>
