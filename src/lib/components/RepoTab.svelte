<script lang="ts">
  import * as api from '#lib/api.ts';
  import { describeError } from '#lib/errors.ts';
  import { autoRefreshIn, combine, type Refreshable } from '#lib/refresh.ts';
  import { settings } from '#lib/settings.svelte.ts';
  import { refreshAfter } from '#lib/settings.ts';
  import type { Repo } from '#lib/types.ts';
  import { VIEWS, type ViewId, type ViewProps } from '#lib/views.ts';
  import RefreshControl from './RefreshControl.svelte';

  let { repo, tab, update, refusals, folds, views, hidden }: Omit<ViewProps, 'track'> & { hidden: boolean } = $props();

  // A view mounts the first time it is shown and then stays mounted, so its data and its folder
  // state survive switching views and tabs.
  let shown = $state<ViewId[]>([]);
  $effect.pre(() => {
    if (!shown.includes(tab.view)) shown.push(tab.view);
  });

  let tracked = $state<Partial<Record<ViewId, () => readonly (Refreshable | null)[]>>>({});
  const loads = $derived((tracked[tab.view]?.() ?? []).filter((load) => load !== null));
  const status = $derived(combine(loads.map((load) => load.status)));
  const refresh = () => void Promise.all(loads.map((load) => load.refresh()));

  function key(event: KeyboardEvent) {
    if (event.key === 'F5' && !hidden) refresh();
  }

  // The view on screen refreshes on its own while the window has focus, at the interval set on the
  // Settings page. The effect reruns when a refresh finishes, the window gains or loses focus, the
  // view or tab on screen changes, or the setting changes, so a stale view refreshes as soon as it
  // is watched again. It only sets a timer and writes no state.
  let focused = $state(document.hasFocus());
  $effect(() => {
    const wait = autoRefreshIn(status, focused && !hidden, Date.now(), refreshAfter(settings.preferences));
    if (wait === null) return;
    const timer = setTimeout(refresh, wait);
    return () => clearTimeout(timer);
  });

  const project = $derived(repo.linked_projects[0]);
  const displayUrl = (r: Repo) => r.html_url.replace(/^https:\/\//, '');
</script>

<svelte:window onkeydown={key} onfocus={() => (focused = true)} onblur={() => (focused = false)} />

<div class="repo-tab" {hidden}>
  <header class="repobar">
    <div class="views" role="group" aria-label="Views">
      {#each VIEWS as view (view.id)}
        <button class:on={tab.view === view.id} aria-pressed={tab.view === view.id} onclick={() => update({ view: view.id })}>
          {view.label}
        </button>
      {/each}
    </div>
    <span class="spacer"></span>
    <div class="meta">
      <!-- The control never shrinks, so its time stays on the button's line and the bar keeps one height. -->
      <div class="refresh-slot">
        <!-- The failure is drawn at the tab's foot, under the view, so the header keeps one height. -->
        <RefreshControl status={{ ...status, failure: null }} {refresh} title="Refresh this view (F5)" />
      </div>
      {#if repo.default_branch}<span class="chip" title="Default branch">⎇ {repo.default_branch}</span>{/if}
      {#if project}
        <button class="project" title="Linked project: {project.title}" aria-label="Linked project: {project.title}" onclick={() => api.openExternal(project.url)}>
          <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true">
            <rect x="1.5" y="2.5" width="13" height="11" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.5" />
            <path d="M6 2.5v11M10 2.5v11" fill="none" stroke="currentColor" stroke-width="1.5" />
          </svg>
        </button>
      {/if}
      <button class="url link" title="Open {repo.html_url} in the browser" onclick={() => api.openExternal(repo.html_url)}>
        {displayUrl(repo)} ↗
      </button>
    </div>
  </header>

  {#each VIEWS as view (view.id)}
    {#if shown.includes(view.id)}
      <div class="view" hidden={tab.view !== view.id}>
        <view.component {repo} {tab} {update} {refusals} {folds} {views} track={(each) => (tracked[view.id] = each)} />
      </div>
    {/if}
  {/each}

  {#if status.failure !== null}
    <p class="refresh-failed" role="alert">Refresh failed. {describeError(status.failure.error, status.failure.what)}</p>
  {/if}
</div>

<style>
  .repo-tab {
    container-type: inline-size;
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .repobar {
    display: flex;
    flex: none;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border);
    min-width: 0;
  }
  .views {
    display: flex;
    flex: none;
    border: 1px solid var(--border);
    border-radius: 5px;
    overflow: hidden;
  }
  .views button {
    padding: 3px 12px;
    border-right: 1px solid var(--border);
  }
  .views button:last-child {
    border-right: 0;
  }
  .views button:hover {
    background: var(--bg-hover);
  }
  .views button.on {
    background: var(--fill);
    color: var(--on-fill);
  }
  .spacer {
    margin-left: auto;
  }
  .meta {
    display: flex;
    flex: 0 1 auto;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .refresh-slot {
    display: flex;
    flex: none;
  }
  .chip {
    flex: 0 1 auto;
    min-width: 3em;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    padding: 1px 8px;
    border: 1px solid var(--border);
    border-radius: 4px;
    font-size: 12px;
  }
  .project {
    display: flex;
    flex: none;
    border: 1px solid var(--border);
    border-radius: 4px;
    padding: 3px 5px;
  }
  .project:hover {
    background: var(--bg-hover);
  }
  /* The URL gives up its width first: it shrinks to an ellipsis before the chips shrink at all. */
  .url {
    flex: 0 100000 auto;
    min-width: 4em;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 600;
  }
  /* At this width and below, the group takes its own line: the smallest parts need 654px on one.
     The tab's width alone decides, so the bar's height never depends on the label. */
  @container (max-width: 700px) {
    .repobar {
      flex-wrap: wrap;
      row-gap: 6px;
    }
    .spacer {
      display: none;
    }
    .meta {
      flex-basis: 100%;
      justify-content: flex-end;
    }
  }
  .view {
    flex: 1;
    display: flex;
    min-height: 0;
    min-width: 0;
  }
  .refresh-failed {
    flex: none;
    margin: 0;
    max-height: 7em;
    overflow-y: auto;
    overflow-wrap: anywhere;
    padding: 6px 12px;
    border-top: 1px solid var(--border);
    font-size: 12px;
    color: var(--danger);
  }
</style>
