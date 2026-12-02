<script lang="ts">
  import * as api from '#lib/api.ts';
  import { describeError } from '#lib/errors.ts';
  import { Load, session } from '#lib/session.svelte.ts';
  import { repoKey, type Repo } from '#lib/types.ts';
  import { Workspace } from '#lib/workspace.svelte.ts';
  import LoadView from './LoadView.svelte';
  import Notice from './Notice.svelte';
  import RefreshControl from './RefreshControl.svelte';
  import { settings } from '#lib/settings.svelte.ts';
  import RepoTab from './RepoTab.svelte';
  import SettingsPage from './SettingsPage.svelte';
  import Sidebar from './Sidebar.svelte';
  import Tabs from './Tabs.svelte';

  const workspace = new Workspace();
  void settings.load();
  const repos = new Load('repository list', api.listRepos);
  let signOutError = $state<string | null>(null);
  const failure = $derived(repos.status.failure);

  const byKey = $derived(
    new Map(repos.current.state.kind === 'ready' ? repos.current.state.value.map((repo): [string, Repo] => [repoKey(repo.ref), repo]) : []),
  );

  /**
   * No key reloads the window, because a reload closes every tab. F5, Ctrl+R, Ctrl+Shift+R and the Browser Refresh key
   * all lose their default here; only F5 refreshes, through RepoTab. Ctrl+R is matched by physical key too, so a
   * non-Latin layout is covered, and never with Alt held, so AltGr characters still type.
   */
  function key(event: KeyboardEvent) {
    const ctrlR = event.ctrlKey && !event.altKey && (event.code === 'KeyR' || event.key.toLowerCase() === 'r');
    if (event.key === 'F5' || event.key === 'BrowserRefresh' || ctrlR) event.preventDefault();
  }

  async function signOut() {
    try {
      await session.signOut();
    } catch (error) {
      signOutError = `Sign-out failed. ${describeError(api.asCoreError(error), 'stored sign-in')}`;
    }
  }
</script>

<svelte:window onkeydown={key} />

<div class="shell">
  <aside class="sidebar">
    <div class="sidebar-head">
      <h2>Repositories</h2>
      <!-- The failure is drawn at the sidebar's foot, so the header keeps one height. -->
      <RefreshControl status={{ ...repos.status, failure: null }} refresh={() => void repos.refresh()} title="Refresh the repository list" />
    </div>
    <LoadView load={repos}>
      {#snippet children(list)}
        <Sidebar repos={list} {workspace} />
      {/snippet}
    </LoadView>
    {#if failure !== null}
      <p class="refresh-failed" role="alert">Refresh failed. {describeError(failure.error, failure.what)}</p>
    {/if}
  </aside>

  <section class="main">
    {#if workspace.openTabs.length === 0 && workspace.settings === 'closed'}
      <Notice title="No repository open">Pick one from the sidebar.</Notice>
    {:else}
      <Tabs {workspace} />
      {#if workspace.settings === 'active'}
        <SettingsPage />
      {/if}
      {#each workspace.openTabs as ref (repoKey(ref))}
        {@const repo = byKey.get(repoKey(ref))}
        {@const tab = workspace.tabState.get(repoKey(ref))}
        {#if repo && tab}
          <RepoTab {repo} {tab} refusals={workspace.refusals} hidden={!workspace.isActive(ref)} update={(change) => workspace.update(ref, change)} />
        {:else if tab && workspace.isActive(ref)}
          <Notice title="{repoKey(ref)} is no longer in your repository list">
            It may have been renamed, transferred or deleted, or you may have lost access to it. Close this tab. If it was renamed, open it again from the sidebar under its new name.
          </Notice>
        {/if}
      {/each}
    {/if}
  </section>
</div>

<footer class="status">
  <span>{repos.current.state.kind === 'ready' ? `${repos.current.state.value.length} repositories` : 'Loading repositories'}</span>
  <span>{workspace.openTabs.length} open</span>
  {#if signOutError}<span class="error" role="alert">{signOutError}</span>{/if}
  <button class="foot-button settings" aria-pressed={workspace.settings === 'active'} onclick={() => workspace.openSettings()}>
    <svg viewBox="0 0 16 16" width="13" height="13" aria-hidden="true">
      <circle cx="8" cy="8" r="2.25" fill="none" stroke="currentColor" stroke-width="1.5" />
      <path
        d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4"
        fill="none"
        stroke="currentColor"
        stroke-width="1.5"
        stroke-linecap="round"
      />
    </svg>
    Settings
  </button>
  <button class="foot-button" onclick={signOut}>Sign out</button>
</footer>

<style>
  .shell {
    flex: 1;
    display: flex;
    min-height: 0;
  }
  .sidebar {
    width: 260px;
    flex: none;
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-right: 1px solid var(--border);
    background: var(--bg-chrome);
  }
  .sidebar-head {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 8px 10px 4px;
  }
  h2 {
    margin: 0;
    padding-top: 2px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .refresh-failed {
    flex: none;
    margin: 0;
    max-height: 7em;
    overflow-y: auto;
    overflow-wrap: anywhere;
    padding: 6px 10px;
    border-top: 1px solid var(--border);
    font-size: 12px;
    color: var(--danger);
  }
  .main {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .status {
    height: 24px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 0 10px;
    border-top: 1px solid var(--border);
    background: var(--bg-chrome);
    color: var(--text-muted);
    font-size: 12px;
  }
  .error {
    color: var(--danger);
  }
  .foot-button {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 0 6px;
    border-radius: 3px;
  }
  .settings {
    margin-left: auto;
  }
  .foot-button:hover {
    background: var(--bg-hover);
    color: var(--text);
  }
</style>
