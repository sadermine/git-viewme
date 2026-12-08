<script lang="ts">
  import * as api from '#lib/api.ts';
  import { describeError } from '#lib/errors.ts';
  import { siteOf } from '#lib/reader.ts';
  import { settings } from '#lib/settings.svelte.ts';
  import { parseSites } from '#lib/settings.ts';
  import type { CoreError } from '#lib/types.ts';

  /** Asks before a link in rendered Markdown opens in the system browser. It opens the link only
   *  from Open in browser; Cancel, Escape and a refused save open nothing. */
  let { href, onclose }: { href: string; onclose: () => void } = $props();

  /** The host the checkbox offers, or null when it is not one core would save. */
  const host = $derived.by(() => {
    const site = siteOf(href);
    return site !== null && parseSites(site).ok ? site : null;
  });
  let approve = $state(false);
  let saveError = $state<CoreError | null>(null);

  function show(dialog: HTMLDialogElement) {
    dialog.showModal();
  }

  async function openIt() {
    const preferences = settings.preferences;
    if (approve && host !== null && preferences !== null && !preferences.approved_sites.includes(host)) {
      saveError = await settings.save({ approved_sites: [...preferences.approved_sites, host] });
      if (saveError !== null) return;
    }
    void api.openExternal(href);
    onclose();
  }

  /** Escape is taken here and default-prevented, so the card reader under the dialog stays open. */
  function key(event: KeyboardEvent) {
    if (event.key !== 'Escape') return;
    event.preventDefault();
    onclose();
  }
</script>

<dialog aria-labelledby="link-prompt-title" {@attach show} onkeydown={key} oncancel={(event) => event.preventDefault()}>
  <h2 id="link-prompt-title">Open this link in your browser?</h2>
  <p class="address mono">{href}</p>
  {#if host !== null}
    <label class="choice">
      <input type="checkbox" bind:checked={approve} />
      <span>Add {host} to approved sites</span>
    </label>
  {/if}
  {#if saveError !== null}
    <p class="error" role="alert">{host} was not added and the link was not opened. {describeError(saveError, 'settings')}</p>
  {/if}
  <div class="buttons">
    <button class="primary" onclick={openIt}>Open in browser</button>
    <button onclick={onclose}>Cancel</button>
  </div>
</dialog>

<style>
  dialog {
    max-width: min(560px, calc(100vw - 32px));
    padding: 16px 18px;
    border: 1px solid var(--border);
    border-radius: 6px;
    color: var(--text);
    background: var(--bg);
  }
  dialog::backdrop {
    background: color-mix(in srgb, var(--fill) 35%, transparent);
  }
  h2 {
    margin: 0 0 8px;
    font-size: 14px;
    font-weight: 600;
  }
  p {
    margin: 0 0 10px;
  }
  .address {
    overflow-wrap: anywhere;
  }
  .choice {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 12px;
  }
  .error {
    color: var(--danger);
  }
  .buttons {
    display: flex;
    gap: 8px;
  }
  button {
    padding: 2px 12px;
    border: 1px solid var(--border);
    border-radius: 4px;
    background: var(--bg);
  }
  button:hover {
    background: var(--bg-hover);
  }
  .primary {
    border-color: var(--fill);
    color: var(--on-fill);
    background: var(--fill);
  }
  .primary:hover {
    background: var(--fill);
    opacity: 0.9;
  }
</style>
