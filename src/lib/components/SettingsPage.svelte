<script lang="ts">
  import { describeError } from '#lib/errors.ts';
  import { settings } from '#lib/settings.svelte.ts';
  import { parseMinutes } from '#lib/settings.ts';
  import type { CardLayout, CoreError, Preferences } from '#lib/types.ts';

  const LAYOUTS: { id: CardLayout; label: string; detail: string }[] = [
    { id: 'stacked', label: 'Stacked', detail: 'Title, number and labels, with Move to below.' },
    { id: 'title_left', label: 'Side by side, title left', detail: 'Number and title on the left; Move to and the labels on the right.' },
    { id: 'title_right', label: 'Side by side, title right', detail: 'Move to and the labels on the left; number and title on the right.' },
  ];

  const preferences = $derived(settings.preferences);
  let saveError = $state<CoreError | null>(null);
  let minutesError = $state<string | null>(null);
  /** What the interval field shows while it is being edited; null shows the saved value. */
  let typed = $state<string | null>(null);

  async function save(change: Partial<Preferences>) {
    saveError = await settings.save(change);
  }

  function commitMinutes() {
    if (typed === null || preferences === null) return;
    const parsed = parseMinutes(typed);
    typed = null;
    if (!parsed.ok) {
      minutesError = `${parsed.message} The interval stays at ${preferences.auto_refresh_minutes} min.`;
      return;
    }
    minutesError = null;
    if (parsed.minutes !== preferences.auto_refresh_minutes) void save({ auto_refresh_minutes: parsed.minutes });
  }

  function minutesKey(event: KeyboardEvent) {
    if (event.key === 'Enter') commitMinutes();
    else if (event.key === 'Escape') {
      typed = null;
      minutesError = null;
    }
  }
</script>

<div class="page">
  <h1>Settings</h1>
  {#if preferences === null}
    {#if settings.loadError !== null}
      <p class="error" role="alert">The settings could not be read. {describeError(settings.loadError, 'settings')}</p>
    {:else}
      <p class="muted">Loading the settings…</p>
    {/if}
  {:else}
    <fieldset>
      <legend>Card layout</legend>
      <p class="muted">How cards show on a Project board's lanes.</p>
      {#each LAYOUTS as layout (layout.id)}
        <label class="choice">
          <input
            type="radio"
            name="card-layout"
            value={layout.id}
            checked={preferences.card_layout === layout.id}
            onchange={() => void save({ card_layout: layout.id })}
          />
          <span>
            {layout.label}
            <span class="muted detail">{layout.detail}</span>
          </span>
        </label>
      {/each}
    </fieldset>

    <fieldset>
      <legend>Automatic refresh</legend>
      <p class="muted">Refreshes the view on screen while the window has focus. Refresh and F5 work either way.</p>
      <label class="choice">
        <input type="checkbox" checked={preferences.auto_refresh} onchange={(event) => void save({ auto_refresh: event.currentTarget.checked })} />
        <span>Refresh the view on screen on its own</span>
      </label>
      <label class="minutes">
        <span>Every</span>
        <input
          type="text"
          inputmode="numeric"
          size="5"
          aria-describedby="minutes-hint"
          aria-invalid={minutesError !== null}
          value={typed ?? String(preferences.auto_refresh_minutes)}
          oninput={(event) => (typed = event.currentTarget.value)}
          onkeydown={minutesKey}
          onblur={commitMinutes}
        />
        <span>minutes</span>
      </label>
      <p id="minutes-hint" class="muted">From 1 to 1440, counted from the view's last finished refresh.</p>
      {#if minutesError !== null}<p class="error" role="alert">{minutesError}</p>{/if}
    </fieldset>

    {#if saveError !== null}
      <p class="error" role="alert">The change was not saved. {describeError(saveError, 'settings')}</p>
    {/if}
  {/if}
</div>

<style>
  .page {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 16px;
    min-height: 0;
    overflow-y: auto;
    padding: 20px 28px;
  }
  h1 {
    margin: 0;
    font-size: 20px;
    font-weight: 600;
  }
  fieldset {
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-width: 640px;
    margin: 0;
    padding: 12px 16px 14px;
    border: 1px solid var(--border);
    border-radius: 6px;
  }
  legend {
    padding: 0 4px;
    font-weight: 600;
  }
  p {
    margin: 0;
  }
  .muted {
    color: var(--text-muted);
  }
  .choice {
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }
  .choice input {
    margin: 3px 0 0;
  }
  .detail {
    display: block;
    font-size: 12px;
  }
  .minutes {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .minutes input {
    padding: 2px 6px;
    border: 1px solid var(--border);
    border-radius: 4px;
    color: var(--text);
    background: var(--bg);
    font: inherit;
  }
  .minutes input[aria-invalid='true'] {
    border-color: var(--danger);
  }
  .error {
    color: var(--danger);
  }
</style>
