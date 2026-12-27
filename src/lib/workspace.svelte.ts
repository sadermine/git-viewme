import { SvelteMap } from 'svelte/reactivity';
import type { Folds, ViewState } from './board';
import { repoKey, type CoreError, type RepoRef } from './types';
import type { ViewId } from './views';

export type RepoTabState = { view: ViewId; selectedPath: string | null };

/** A card move GitHub refused, shown above that project's board until it is dismissed or the card
 *  is moved again. `from` and `to` are the names of the lane the card left and the lane it was
 *  moving to, as shown when the move began; the card reader's banner names them, because after the
 *  undo the board no longer shows where the card was going. */
export type MoveRefusal = { itemId: string; title: string; from: string; to: string; error: CoreError };

/** The Settings tab: not in the strip, in it behind a repository tab, or on screen. One state
 *  rather than an entry in `openTabs`, so there can never be two. */
export type SettingsTab = 'closed' | 'open' | 'active';

/** The open repository tabs. One lives for each signed-in session and is dropped on sign-out. */
export class Workspace {
  openTabs = $state<RepoRef[]>([]);
  /** The repository tab last on screen. It stays set while Settings is on screen, so closing
   *  Settings goes back to it. */
  activeTab = $state<RepoRef | null>(null);
  settings = $state<SettingsTab>('closed');
  /** Keyed by "owner/name". */
  tabState = new SvelteMap<string, RepoTabState>();
  /** The refused moves on each project, one per card, keyed by "owner/number". It lives here rather than in
   *  the Project view so that a refusal arriving after its tab closed is still shown when the tab
   *  opens again, and it is dropped with the workspace at sign-out. */
  refusals = new SvelteMap<string, MoveRefusal[]>();
  /** Each project's folded lanes, keyed by "owner/number": the Settings template kept when its
   *  board was first shown, and the lanes toggled since in each mode. It lives here so that folds
   *  outlive the tab, and it is dropped with the workspace at sign-out. */
  folds = new SvelteMap<string, Folds>();
  /** Each project's mode and its Up next, Show Done and Hide unlinked settings, keyed by
   *  "owner/number". A project with no entry shows `INITIAL_VIEW`. It lives here so that they
   *  outlive the tab, and it is dropped with the workspace at sign-out. */
  views = new SvelteMap<string, ViewState>();

  /** False for every repository while Settings is on screen, so each of their tabs is hidden and
   *  none refreshes on its own or takes F5. */
  isActive(ref: RepoRef): boolean {
    return this.settings !== 'active' && this.activeTab !== null && repoKey(this.activeTab) === repoKey(ref);
  }

  openSettings(): void {
    this.settings = 'active';
  }

  closeSettings(): void {
    this.settings = 'closed';
  }

  isOpen(ref: RepoRef): boolean {
    return this.tabState.has(repoKey(ref));
  }

  open(ref: RepoRef): void {
    if (!this.isOpen(ref)) {
      this.openTabs.push(ref);
      this.tabState.set(repoKey(ref), { view: 'files', selectedPath: null });
    }
    this.activeTab = ref;
    if (this.settings === 'active') this.settings = 'open';
  }

  close(ref: RepoRef): void {
    const key = repoKey(ref);
    const index = this.openTabs.findIndex((tab) => repoKey(tab) === key);
    if (index === -1) return;
    this.openTabs.splice(index, 1);
    this.tabState.delete(key);
    if (this.activeTab !== null && repoKey(this.activeTab) === key) {
      this.activeTab = this.openTabs[Math.min(index, this.openTabs.length - 1)] ?? null;
    }
    // With the last repository tab gone, Settings is the only tab left, so it comes on screen.
    if (this.activeTab === null && this.settings === 'open') this.settings = 'active';
  }

  update(ref: RepoRef, change: Partial<RepoTabState>): void {
    const key = repoKey(ref);
    const state = this.tabState.get(key);
    if (state) this.tabState.set(key, { ...state, ...change });
  }
}
