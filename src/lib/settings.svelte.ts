import * as api from './api';
import type { CoreError, Preferences } from './types';

/** The Settings page's choices, read from core once and kept for the app's life. Until they have
 *  loaded, or when they cannot be read, `preferences` is null: cards are stacked, long lines wrap
 *  and nothing refreshes on its own. Core holds the defaults; this holds no copy of them. */
class SettingsStore {
  preferences = $state.raw<Preferences | null>(null);
  loadError = $state.raw<CoreError | null>(null);
  #loading: Promise<void> | null = null;

  /** Reads the settings the first time it is called, and again after a failed read. */
  load(): Promise<void> {
    this.#loading ??= (async () => {
      try {
        this.preferences = await api.preferences();
        this.loadError = null;
      } catch (error) {
        this.loadError = api.asCoreError(error);
        this.#loading = null;
      }
    })();
    return this.#loading;
  }

  /** Shows the change at once and saves it. If core refuses it, the choices go back to what they
   *  were, unless a later change has replaced them, and the refusal is returned. */
  async save(change: Partial<Preferences>): Promise<CoreError | null> {
    const before = this.preferences;
    if (before === null) return this.loadError ?? { kind: 'other', message: 'The settings have not loaded yet.' };
    const next = { ...before, ...change };
    this.preferences = next;
    try {
      await api.savePreferences(next);
      return null;
    } catch (error) {
      if (this.preferences === next) this.preferences = before;
      return api.asCoreError(error);
    }
  }
}

export const settings = new SettingsStore();
