<script lang="ts">
  import { describeError } from '#lib/errors.ts';
  import { settings } from '#lib/settings.svelte.ts';
  import { parseLaneNames, parseMinutes, parseSites } from '#lib/settings.ts';
  import type { CardLayout, CoreError, ExternalLinks, Preferences } from '#lib/types.ts';

  const LAYOUTS: { id: CardLayout; label: string; detail: string }[] = [
    { id: 'stacked', label: 'Stacked', detail: 'Number and the control on the top row, then the title, labels, parent and pills.' },
    { id: 'title_left', label: 'Side by side, title left', detail: 'Number and title on the left; the control and the labels on the right.' },
    { id: 'title_right', label: 'Side by side, title right', detail: 'The control and the labels on the left; number and title on the right.' },
  ];

  const LINK_CHOICES: { id: ExternalLinks; label: string; detail: string }[] = [
    { id: 'nothing', label: 'Do nothing', detail: 'A link to a site that is not approved does nothing when clicked.' },
    { id: 'ask', label: 'Ask first', detail: 'Shows the address and opens it only when you say so.' },
    { id: 'open', label: 'Open in the browser', detail: 'Opens every web link with no prompt.' },
  ];

  const preferences = $derived(settings.preferences);
  let sitesError = $state<string | null>(null);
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

  const FOLD_FIELDS = [
    { key: 'start_folded_lanes', label: 'Lanes' },
    { key: 'start_folded_readiness', label: 'Readiness' },
  ] as const;

  /**
   * Saves a lane-name field when it loses focus and its names differ from the saved ones. The field is
   * rewritten to the parsed names first, so it never keeps a blank line or a repeated name it does not save.
   */
  function commitLaneNames(key: (typeof FOLD_FIELDS)[number]['key'], textarea: HTMLTextAreaElement) {
    if (preferences === null) return;
    const names = parseLaneNames(textarea.value);
    textarea.value = names.join('\n');
    const saved = preferences[key];
    if (names.length !== saved.length || names.some((name, index) => name !== saved[index])) void save({ [key]: names });
  }

  /** Saves the approved sites when the field loses focus and they differ from the saved ones. A
   *  refused line leaves the text as typed, with the reason, and the saved list unchanged. */
  function commitSites(textarea: HTMLTextAreaElement) {
    if (preferences === null) return;
    const parsed = parseSites(textarea.value);
    if (!parsed.ok) {
      sitesError = `${parsed.message} The approved sites are unchanged.`;
      return;
    }
    sitesError = null;
    textarea.value = parsed.sites.join('\n');
    const saved = preferences.approved_sites;
    if (parsed.sites.length !== saved.length || parsed.sites.some((site, index) => site !== saved[index])) void save({ approved_sites: parsed.sites });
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
      <p class="muted">How cards show on a Project board, in Lanes, Readiness and Graph. The control is Move to, or the lane name in the Graph. A choice is saved as soon as you make it.</p>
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
        <span>Refresh the view on screen on its own<span class="muted detail">Saved as soon as you change it.</span></span>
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
      <p id="minutes-hint" class="muted">From 1 to 1440, counted from the view's last finished refresh. Saved when you leave the field or press Enter. Escape cancels the edit.</p>
      {#if minutesError !== null}<p class="error" role="alert">{minutesError}</p>{/if}
    </fieldset>

    <fieldset>
      <legend>Text</legend>
      <label class="choice">
        <input type="checkbox" checked={preferences.word_wrap} onchange={(event) => void save({ word_wrap: event.currentTarget.checked })} />
        <span>Word wrap<span class="muted detail">Long lines in the Files view and in code blocks wrap instead of scrolling sideways. Saved as soon as you change it.</span></span>
      </label>
    </fieldset>

    <fieldset>
      <legend>Markdown files</legend>
      <p class="muted">How the Files view opens a Markdown file. Preview and Source switch between the two either way.</p>
      <label class="choice">
        <input
          type="checkbox"
          checked={preferences.markdown_preview}
          onchange={(event) => void save({ markdown_preview: event.currentTarget.checked })}
        />
        <span>Render Markdown files<span class="muted detail">Saved as soon as you change it.</span></span>
      </label>
    </fieldset>

    <fieldset>
      <legend>Links</legend>
      <p class="muted">
        What a link in a card or a rendered Markdown file does when clicked. A link to an approved site opens in your browser at once; the
        choice below covers every other web link. A choice is saved as soon as you make it.
      </p>
      {#each LINK_CHOICES as choice (choice.id)}
        <label class="choice">
          <input
            type="radio"
            name="external-links"
            value={choice.id}
            checked={preferences.external_links === choice.id}
            onchange={() => void save({ external_links: choice.id })}
          />
          <span>
            {choice.label}
            <span class="muted detail">{choice.detail}</span>
          </span>
        </label>
      {/each}
      <label class="names">
        <span>Approved sites</span>
        <textarea
          rows="3"
          spellcheck="false"
          aria-describedby="sites-hint"
          aria-invalid={sitesError !== null}
          value={preferences.approved_sites.join('\n')}
          onblur={(event) => commitSites(event.currentTarget)}
        ></textarea>
      </label>
      <p id="sites-hint" class="muted">
        One per line: a host name such as docs.rs, matched exactly, or *. and a host name, such as *.example.com, for every site under it.
        Only https links open at once. Saved when you leave the field.
      </p>
      {#if sitesError !== null}<p class="error" role="alert">{sitesError}</p>{/if}
    </fieldset>

    <fieldset>
      <legend>Lanes that start folded</legend>
      <p id="folds-hint" class="muted">
        One lane name per line, for each mode of the Project view. A name matches a lane trimmed and in any case. A change applies to
        boards first opened after it; a board already opened keeps its folds until you sign out or quit. Each field is saved when you leave it.
      </p>
      {#each FOLD_FIELDS as field (field.key)}
        <label class="names">
          <span>{field.label}</span>
          <textarea
            rows="3"
            spellcheck="false"
            aria-describedby="folds-hint"
            value={preferences[field.key].join('\n')}
            onblur={(event) => commitLaneNames(field.key, event.currentTarget)}
          ></textarea>
        </label>
      {/each}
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
  .names {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .names textarea {
    max-width: 320px;
    padding: 4px 6px;
    border: 1px solid var(--border);
    border-radius: 4px;
    color: var(--text);
    background: var(--bg);
    font: inherit;
    resize: vertical;
  }
  .minutes input[aria-invalid='true'],
  .names textarea[aria-invalid='true'] {
    border-color: var(--danger);
  }
  .error {
    color: var(--danger);
  }
</style>
