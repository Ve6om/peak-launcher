<script lang="ts">
  import { t } from '$lib/i18n.svelte';
  import { tick } from 'svelte';
  import { Copy, Check, Eraser, FolderOpen, Search, SquareArrowOutUpRight, Pin, PinOff, Play, OctagonX, WrapText, ArrowDownToLine, Share2, LoaderCircle, X } from '@lucide/svelte';
  import { api } from '$lib/api';
  import { shareLog } from '$lib/state.svelte';
  import type { LogLine } from '$lib/types';
  import { parseColors, type Segment } from '$lib/ansi';
  import { streaming, shownLogLine } from '$lib/privacy.svelte';

  let {
    instanceId,
    logs,
    running,
    windowed = false,
    pinned = false,
    onclear,
    onplay,
    onpin
  }: {
    instanceId: string;
    logs: LogLine[];
    running: boolean;
    /** Shown in its own window: fills it and swaps "Pop out" for "Keep on top". */
    windowed?: boolean;
    pinned?: boolean;
    onclear: () => void;
    /** Only offered in the pop-out; the instance page has its own Play button. */
    onplay?: () => void;
    onpin?: () => void;
  } = $props();

  let el = $state<HTMLDivElement>();
  let follow = $state(true);
  let wrap = $state(true);
  let query = $state('');
  let level = $state<'all' | 'warn' | 'error'>('all');
  let copied = $state(false);
  let confirmKill = $state(false);
  let searchEl = $state<HTMLInputElement>();
  /** Share asks once more first: the link is public. */
  let confirmShare = $state(false);
  let sharing = $state(false);
  let shareTimer: ReturnType<typeof setTimeout> | undefined;

  async function share() {
    if (!confirmShare) {
      confirmShare = true;
      clearTimeout(shareTimer);
      shareTimer = setTimeout(() => (confirmShare = false), 4000);
      return;
    }
    confirmShare = false;
    sharing = true;
    await shareLog(instanceId);
    sharing = false;
  }

  /** A line split around what the filter matched, for highlighting. */
  function pieces(text: string, q: string) {
    const out: { t: string; hit: boolean }[] = [];
    const low = text.toLowerCase();
    let at = 0;
    for (let i = low.indexOf(q); i >= 0 && q; i = low.indexOf(q, i + q.length)) {
      if (i > at) out.push({ t: text.slice(at, i), hit: false });
      out.push({ t: text.slice(i, i + q.length), hit: true });
      at = i + q.length;
    }
    if (at < text.length) out.push({ t: text.slice(at), hit: false });
    return out;
  }
  const needle = $derived(query.trim().toLowerCase());

  function onkey(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
      e.preventDefault();
      searchEl?.focus();
      searchEl?.select();
    }
  }
  let killTimer: ReturnType<typeof setTimeout> | undefined;

  interface Row {
    /** Unique per line, so the list is matched up line by line: new output
     *  only draws the new lines, even after old ones are dropped. */
    id: number;
    text: string;
    stream: LogLine['stream'];
    segs: Segment[] | null;
    warn: boolean;
    err: boolean;
  }
  let nextId = 0;

  // Parsed text is cached by the raw line (games repeat themselves a lot), and
  // each line keeps its row, so new output doesn't redo the whole log.
  // Streamer mode changes what a line shows, so it starts fresh caches.
  const caches = $derived.by(() => {
    streaming();
    return { text: new Map<string, Omit<Row, 'stream' | 'id'>>(), rows: new WeakMap<LogLine, Row>() };
  });
  function row(l: LogLine): Row {
    let r = caches.rows.get(l);
    if (r) return r;
    let p = caches.text.get(l.line);
    if (!p) {
      const line = shownLogLine(l.line);
      const segs = parseColors(line);
      const text = segs ? segs.map((x) => x.text).join('') : line;
      p = {
        text,
        segs: segs && segs.some((x) => x.style) ? segs : null,
        warn: /\bWARN/.test(text),
        err: /\b(ERROR|FATAL)|Exception/.test(text)
      };
      if (caches.text.size > 20000) caches.text.clear();
      caches.text.set(l.line, p);
    }
    r = { ...p, id: nextId++, stream: l.stream };
    caches.rows.set(l, r);
    return r;
  }

  const rows = $derived(logs.map(row));
  const shown = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return rows.filter((r) => {
      if (level === 'error' && !r.err) return false;
      if (level === 'warn' && !r.warn && !r.err) return false;
      return !q || r.text.toLowerCase().includes(q);
    });
  });
  const counts = $derived({ warn: rows.filter((r) => r.warn).length, error: rows.filter((r) => r.err).length });

  $effect(() => {
    shown.length;
    if (follow && el) tick().then(() => el && (el.scrollTop = el.scrollHeight));
  });

  // Scrolling up pauses auto-scroll; reaching the bottom turns it back on.
  function onscroll() {
    if (!el) return;
    follow = el.scrollHeight - el.scrollTop - el.clientHeight < 24;
  }

  function jumpToEnd() {
    follow = true;
    el?.scrollTo({ top: el.scrollHeight });
  }

  async function copy() {
    await navigator.clipboard.writeText(shown.map((r) => r.text).join('\n'));
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }

  function kill() {
    if (!confirmKill) {
      confirmKill = true;
      clearTimeout(killTimer);
      killTimer = setTimeout(() => (confirmKill = false), 3000);
      return;
    }
    confirmKill = false;
    api.stop(instanceId);
  }
</script>

<svelte:window onkeydown={onkey} />

<div class="console" class:windowed>
  <div class="bar">
    <span class="status" class:on={running}><i></i>{running ? t('Running') : t('Stopped')}</span>

    <label class="search">
      <Search size={14} />
      <input placeholder={t('Filter output (Ctrl+F)')} bind:value={query} bind:this={searchEl} spellcheck="false" onkeydown={(e) => e.key === 'Escape' && (query = '')} />
      {#if needle}
        <span class="hits">{shown.length}</span>
        <button class="clear" aria-label={t('Clear filter')} onclick={() => (query = '')}><X size={12} /></button>
      {/if}
    </label>

    <div class="seg" role="group" aria-label={t('Show')}>
      <button class:active={level === 'all'} onclick={() => (level = 'all')}>{t('All')}</button>
      <button class:active={level === 'warn'} onclick={() => (level = 'warn')}>{t('Warnings')}{#if counts.warn}<span class="n warn">{counts.warn}</span>{/if}</button>
      <button class:active={level === 'error'} onclick={() => (level = 'error')}>{t('Errors')}{#if counts.error}<span class="n err">{counts.error}</span>{/if}</button>
    </div>

    <div class="spacer"></div>

    <button class="btn ghost icon" class:on={wrap} title={t('Wrap long lines')} aria-label={t('Wrap long lines')} onclick={() => (wrap = !wrap)}><WrapText size={15} /></button>
    <button class="btn ghost icon" title={copied ? t('Copied') : t('Copy log')} aria-label={t('Copy log')} disabled={!shown.length} onclick={copy}>
      {#if copied}<Check size={15} />{:else}<Copy size={15} />{/if}
    </button>
    <button
      class="btn ghost icon share"
      class:armed={confirmShare}
      title={confirmShare ? t('Click again to upload. The link is public; Peak hides your user name, Minecraft name and sign-in token first.') : t('Share log as a link (mclo.gs)')}
      aria-label={t('Share log')}
      disabled={sharing}
      onclick={share}
    >
      {#if sharing}<LoaderCircle size={15} class="spin" />{:else if confirmShare}<Check size={15} />{:else}<Share2 size={15} />{/if}
    </button>
    <button class="btn ghost icon" title={t('Clear')} aria-label={t('Clear')} disabled={!logs.length} onclick={onclear}><Eraser size={15} /></button>
    <button class="btn ghost icon" title={t('Open instance folder')} aria-label={t('Open instance folder')} onclick={() => api.openFolder(instanceId)}><FolderOpen size={15} /></button>
    {#if windowed}
      <button class="btn ghost icon" class:on={pinned} title={pinned ? t('Stop keeping on top') : t('Keep on top')} aria-label={t('Keep on top')} onclick={onpin}>
        {#if pinned}<PinOff size={15} />{:else}<Pin size={15} />{/if}
      </button>
    {:else}
      <button class="btn ghost icon" title={t('Open in its own window')} aria-label={t('Pop out')} onclick={() => api.openConsoleWindow(instanceId)}><SquareArrowOutUpRight size={15} /></button>
    {/if}

    {#if running}
      <button class="btn kill" class:confirm={confirmKill} onclick={kill}><OctagonX size={15} /> {confirmKill ? t('Click to confirm') : t('Kill')}</button>
    {:else if windowed && onplay}
      <button class="btn primary" onclick={onplay}><Play size={15} /> {t('Play')}</button>
    {/if}
  </div>

  <div class="log" class:nowrap={!wrap} bind:this={el} {onscroll}>
    {#each shown as l (l.id)}
      <!-- One line on purpose: lines keep their whitespace. -->
      <div class="line {l.stream}" class:warn={l.warn} class:err={l.err}>{#if needle}{#each pieces(l.text, needle) as p, j (j)}{#if p.hit}<mark>{p.t}</mark>{:else}{p.t}{/if}{/each}{:else if l.segs}{#each l.segs as seg, j (j)}<span style={seg.style || undefined}>{seg.text}</span>{/each}{:else}{l.text}{/if}</div>
    {:else}
      <div class="empty">
        {#if logs.length}{t('No lines match.')}{:else if running}{t('Waiting for output…')}{:else}{t('Game output will appear here when you press Play.')}{/if}
      </div>
    {/each}
  </div>

  {#if !follow && shown.length}
    <button class="btn end" onclick={jumpToEnd}><ArrowDownToLine size={14} /> {t('Jump to latest')}</button>
  {/if}
</div>

<style>
  .console {
    position: relative;
    display: flex;
    flex-direction: column;
    height: calc(100vh - 470px);
    min-height: 280px;
    border-radius: var(--radius);
    border: 1px solid var(--stroke);
    overflow: hidden;
    background: rgba(5, 6, 10, 0.6);
    backdrop-filter: blur(14px);
  }
  .console.windowed {
    height: 100vh;
    min-height: 0;
    border: none;
    border-radius: 0;
    background: #07080d;
    backdrop-filter: none;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 8px 6px 12px;
    border-bottom: 1px solid var(--stroke);
    flex-wrap: wrap;
  }
  .status {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 12px;
    color: var(--faint);
    margin-right: 4px;
    min-width: 70px;
  }
  .status i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--faint);
  }
  .status.on {
    color: #86efac;
  }
  .status.on i {
    background: #4ade80;
    box-shadow: 0 0 8px #4ade80;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 10px;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--stroke);
    color: var(--faint);
    width: 190px;
  }
  .hits {
    font-size: 11px;
    color: var(--faint);
  }
  .clear {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    border-radius: 5px;
    color: var(--faint);
  }
  .clear:hover {
    color: var(--text);
    background: rgba(255, 255, 255, 0.08);
  }
  .line :global(mark) {
    border-radius: 2px;
    color: inherit;
    background: color-mix(in srgb, var(--accent) 40%, transparent);
  }
  .share.armed {
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 16%, transparent);
  }
  .search input {
    flex: 1;
    min-width: 0;
    background: none;
    border: none;
    outline: none;
    color: var(--text);
    font: inherit;
    font-size: 12.5px;
  }
  .seg {
    display: flex;
    padding: 2px;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--stroke);
  }
  .seg button {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 24px;
    padding: 0 9px;
    border: none;
    border-radius: 6px;
    background: none;
    color: var(--muted);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }
  .seg button.active {
    background: rgba(255, 255, 255, 0.09);
    color: var(--text);
  }
  .n {
    font-size: 10.5px;
    padding: 0 5px;
    border-radius: 99px;
    line-height: 16px;
  }
  .n.warn {
    background: rgba(252, 211, 77, 0.15);
    color: #fcd34d;
  }
  .n.err {
    background: rgba(253, 164, 175, 0.15);
    color: #fda4af;
  }
  .spacer {
    flex: 1;
  }
  .icon.on {
    color: var(--accent);
  }
  .kill {
    color: #fda4af;
    border-color: rgba(253, 164, 175, 0.3);
    margin-left: 4px;
  }
  .kill:hover,
  .kill.confirm {
    background: rgba(239, 68, 68, 0.18);
    border-color: rgba(239, 68, 68, 0.55);
    color: #fecaca;
  }
  .primary {
    margin-left: 4px;
  }
  .log {
    flex: 1;
    overflow: auto;
    padding: 12px 16px;
    font-family: 'JetBrains Mono', 'Cascadia Code', Consolas, monospace;
    font-size: 12px;
    line-height: 1.6;
    user-select: text;
  }
  .line {
    white-space: pre-wrap;
    word-break: break-all;
    color: #c4c9d8;
  }
  /* Lines out of view aren't laid out, which keeps a full console cheap.
     Not without wrapping: it would clip lines wider than the panel. */
  .log:not(.nowrap) .line {
    content-visibility: auto;
    contain-intrinsic-size: auto 19px;
  }
  .nowrap .line {
    white-space: pre;
    word-break: normal;
  }
  .line.launcher {
    color: var(--accent-2);
  }
  .line.warn {
    color: #fcd34d;
  }
  .line.err {
    color: #fda4af;
  }
  .empty {
    color: var(--faint);
  }
  .end {
    position: absolute;
    right: 18px;
    bottom: 16px;
    font-size: 12px;
    box-shadow: 0 6px 20px rgba(0, 0, 0, 0.5);
  }
</style>
