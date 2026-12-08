<script lang="ts">
  import { tick } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import * as api from '#lib/api.ts';
  import LoadView from '#lib/components/LoadView.svelte';
  import Markdown from '#lib/components/Markdown.svelte';
  import Notice from '#lib/components/Notice.svelte';
  import { repoPath } from '#lib/files.ts';
  import { chain } from '#lib/refresh.ts';
  import { Load } from '#lib/session.svelte.ts';
  import { settings } from '#lib/settings.svelte.ts';
  import { wordWrap } from '#lib/settings.ts';
  import type { TreeEntry } from '#lib/types.ts';
  import type { ViewProps } from '#lib/views.ts';

  let { repo, tab, update, track }: ViewProps = $props();

  const branch = $derived(repo.default_branch);
  // A derived primitive, so switching views (which replaces `tab`) does not refetch the file.
  const selectedPath = $derived(tab.selectedPath);
  const expanded = new SvelteSet<string>();

  // Primitives, so a sidebar refresh that replaces `repo` with an equal one does not reload the tree.
  const owner = $derived(repo.ref.owner);
  const name = $derived(repo.ref.name);

  const tree = $derived.by(() => {
    const ref = { owner, name };
    return branch === null ? null : new Load('file tree', () => api.fileTree(ref, branch));
  });

  const content = $derived.by(() => {
    const ref = { owner, name };
    const path = selectedPath;
    return branch === null || path === null ? null : new Load('file', () => api.fileContent(ref, branch, path));
  });

  // One definition decides both the "no longer exists" notice and whether a refresh asks for the file.
  const listed = $derived(
    tree?.current.state.kind === 'ready' &&
      selectedPath !== null &&
      tree.current.state.value.some((entry) => entry.path === selectedPath),
  );

  // A refresh asks for the file only once the tree has answered and still lists it (#44).
  const files = $derived(tree && chain(tree, () => (listed ? content : null)));

  $effect.pre(() => track(() => [files]));

  /** Preview or Source, as last pressed for the file on screen. Cleared when a file is picked from
   *  the tree, so each file opens as the settings say, and kept through a refresh. */
  let viewChoice = $state<{ path: string; preview: boolean } | null>(null);

  const rendered = $derived.by(() => {
    const state = content?.current.state;
    return state?.kind === 'ready' && state.value.kind === 'text' ? state.value.markdown : null;
  });

  // Until the settings load, or when they cannot be read, a Markdown file opens as source.
  const preview = $derived(
    viewChoice !== null && viewChoice.path === selectedPath ? viewChoice.preview : (settings.preferences?.markdown_preview ?? false),
  );

  function choose(path: string, value: boolean) {
    viewChoice = { path, preview: value };
  }

  function open(path: string) {
    viewChoice = null;
    update({ selectedPath: path });
  }

  let nav = $state<HTMLElement>();

  /** Opens a link of a Markdown file in the app when it names a path the tree on screen lists, in
   *  the repository and branch on screen: a file opens with its folders expanded, a folder expands.
   *  Returns false for any other link, so it opens on GitHub as any GitHub link does. */
  function follow(href: string): boolean {
    if (branch === null) return false;
    const path = repoPath(href, { owner, name, branch });
    const state = tree?.current.state;
    if (path === null || state?.kind !== 'ready') return false;
    if (path === '') {
      nav?.scrollTo({ top: 0 });
      return true;
    }
    const entry = state.value.find((item) => item.path === path);
    if (entry === undefined) return false;
    const parts = path.split('/');
    for (let i = 1; i < parts.length; i++) expanded.add(parts.slice(0, i).join('/'));
    if (entry.kind === 'dir') expanded.add(path);
    else if (path !== selectedPath) open(path);
    void tick().then(() => {
      // Compared, never built into a selector, so a path cannot change what is matched.
      const row = Array.from(nav?.querySelectorAll<HTMLElement>('[data-path]') ?? []).find(
        (item) => item.dataset.path === path,
      );
      row?.scrollIntoView({ block: 'nearest' });
      // The link that had the focus went with the file it was in.
      if (entry.kind === 'file') row?.focus();
    });
    return true;
  }

  /** Relies on core returning the tree depth first, so a collapsed folder's contents follow it. */
  function visible(entries: TreeEntry[]): TreeEntry[] {
    const out: TreeEntry[] = [];
    let hiddenPrefix: string | null = null;
    for (const entry of entries) {
      if (hiddenPrefix !== null && entry.path.startsWith(hiddenPrefix)) continue;
      hiddenPrefix = null;
      out.push(entry);
      if (entry.kind === 'dir' && !expanded.has(entry.path)) hiddenPrefix = `${entry.path}/`;
    }
    return out;
  }

  function toggle(path: string) {
    if (!expanded.delete(path)) expanded.add(path);
  }

  const depth = (path: string) => path.split('/').length - 1;
  const baseName = (path: string) => path.slice(path.lastIndexOf('/') + 1);

  function lines(text: string): string[] {
    const all = text.split(/\r?\n/);
    if (all.length > 1 && all[all.length - 1] === '') all.pop();
    return all;
  }

  function formatSize(bytes: number): string {
    if (bytes < 1024) return `${bytes} bytes`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }

  function blobUrl(branchName: string, path: string): string {
    const encode = (value: string) => value.split('/').map(encodeURIComponent).join('/');
    return `${repo.html_url}/blob/${encode(branchName)}/${encode(path)}`;
  }
</script>

{#if branch === null || tree === null}
  <Notice title="This repository is empty">It has no commits yet, so there are no files to show.</Notice>
{:else}
  <LoadView load={tree}>
    {#snippet children(entries)}
      <div class="files">
        <nav class="tree" aria-label="Files" bind:this={nav}>
          {#each visible(entries) as entry (entry.path)}
            <button
              class="row"
              data-path={entry.path}
              class:selected={entry.path === selectedPath}
              style:padding-left="{8 + depth(entry.path) * 14}px"
              title={entry.path}
              aria-expanded={entry.kind === 'dir' ? expanded.has(entry.path) : undefined}
              onclick={() => (entry.kind === 'dir' ? toggle(entry.path) : open(entry.path))}
            >
              <span class="twisty" aria-hidden="true">
                {entry.kind === 'dir' ? (expanded.has(entry.path) ? '▾' : '▸') : ''}
              </span>
              <span class="name">{baseName(entry.path)}</span>
            </button>
          {/each}
        </nav>

        <section class="content">
          {#if content === null || selectedPath === null}
            <Notice title="No file open">Pick a file from the tree.</Notice>
          {:else if !listed}
            <Notice title="{baseName(selectedPath)} no longer exists">It is not on {branch} any more. Pick another file from the tree.</Notice>
          {:else}
            <div class="crumbs">
              <div class="path" aria-label="Path">
                {#each selectedPath.split('/') as part, i (i)}
                  {#if i > 0}<span class="sep">/</span>{/if}<span>{part}</span>
                {/each}
              </div>
              {#if rendered !== null}
                <div class="toggle" role="group" aria-label="View">
                  <button aria-pressed={preview} onclick={() => choose(selectedPath, true)}>Preview</button>
                  <button aria-pressed={!preview} onclick={() => choose(selectedPath, false)}>Source</button>
                </div>
              {/if}
            </div>
            <LoadView load={content}>
              {#snippet children(file)}
                {#if file.kind === 'text' && file.markdown !== null && preview}
                  <div class="preview">
                    <div class="page"><Markdown html={file.markdown} openInApp={follow} /></div>
                  </div>
                {:else if file.kind === 'text'}
                  {@const numbered = lines(file.text)}
                  <!-- Each line's number is a CSS counter in .line::before, so a wrapped line keeps one
                       number beside its first row and copied text holds no numbers. -->
                  <div class="code mono">
                    <div class="lines" class:wrap={wordWrap(settings.preferences)} style:--digits={String(numbered.length).length}>
                      {#each numbered as text, i (i)}
                        <div class="line"><span>{#if text === ''}<br />{:else}{text}{/if}</span></div>
                      {/each}
                    </div>
                  </div>
                {:else if file.kind === 'binary'}
                  <Notice title="Binary file not shown">{formatSize(file.size)}</Notice>
                {:else}
                  <Notice title="File too large to show">
                    <span>{formatSize(file.size)}</span>
                    <button class="link" onclick={() => api.openExternal(blobUrl(branch, selectedPath))}>
                      Open it on GitHub
                    </button>
                  </Notice>
                {/if}
              {/snippet}
            </LoadView>
          {/if}
        </section>
      </div>
    {/snippet}
  </LoadView>
{/if}

<style>
  .files {
    flex: 1;
    display: flex;
    min-width: 0;
    min-height: 0;
  }
  .tree {
    width: 280px;
    flex: none;
    overflow: auto;
    padding: 4px 0;
    border-right: 1px solid var(--border);
  }
  .row {
    display: flex;
    width: 100%;
    align-items: center;
    gap: 4px;
    padding: 2px 8px;
    text-align: left;
    white-space: nowrap;
  }
  .row:hover {
    background: var(--bg-hover);
  }
  .row.selected {
    background: var(--bg-selected);
  }
  .twisty {
    width: 1em;
    flex: none;
    color: var(--text-muted);
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .content {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .crumbs {
    flex: none;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 6px 12px;
    border-bottom: 1px solid var(--border);
  }
  .path {
    flex: 1;
    min-width: 0;
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .path span:last-child {
    color: var(--text);
  }
  .toggle {
    flex: none;
    display: flex;
  }
  .toggle button {
    padding: 0 10px;
    border: 1px solid var(--border);
    color: var(--text);
    background: var(--bg);
  }
  .toggle button:first-child {
    border-radius: 4px 0 0 4px;
  }
  .toggle button:last-child {
    margin-left: -1px;
    border-radius: 0 4px 4px 0;
  }
  .toggle button:hover {
    background: var(--bg-hover);
  }
  .toggle button[aria-pressed='true'] {
    background: var(--bg-selected);
  }
  .preview {
    flex: 1;
    overflow: auto;
    min-height: 0;
  }
  .page {
    max-width: 860px;
    margin: 0 auto;
    padding: 12px 16px 24px;
  }
  .sep {
    padding: 0 4px;
  }
  .code {
    flex: 1;
    overflow: auto;
    min-height: 0;
  }
  .lines {
    counter-reset: line;
    padding: 8px 0;
    line-height: 1.5;
  }
  .lines:not(.wrap) {
    /* Every line as wide as the longest, so a number stays pinned over the whole scroll. */
    width: max-content;
    min-width: 100%;
  }
  .line {
    display: flex;
    counter-increment: line;
  }
  .line::before {
    content: counter(line) / "";
    position: sticky;
    left: 0;
    flex: none;
    width: calc(var(--digits) * 1ch);
    padding: 0 12px;
    text-align: right;
    color: var(--text-muted);
    background: var(--bg-chrome);
    border-right: 1px solid var(--border);
    user-select: none;
  }
  .line span {
    padding: 0 12px;
    white-space: pre;
  }
  .wrap .line span {
    flex: 1;
    min-width: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
