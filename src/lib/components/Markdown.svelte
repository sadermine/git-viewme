<script lang="ts">
  import { tick } from 'svelte';
  import * as api from '#lib/api.ts';
  import { linkAction } from '#lib/reader.ts';
  import { settings } from '#lib/settings.svelte.ts';
  import { wordWrap } from '#lib/settings.ts';
  import type { RenderedHtml } from '#lib/types.ts';
  import LinkPrompt from './LinkPrompt.svelte';

  let { html }: { html: RenderedHtml } = $props();

  /** The link the Ask first dialog is asking about, and the anchor that gets the focus back. */
  let asking = $state<{ href: string; anchor: HTMLAnchorElement } | null>(null);

  /** A link in rendered Markdown never navigates the window: every anchor's default is canceled,
   *  and `linkAction` decides whether it opens in the system browser, asks first or does nothing. */
  function guardLinks(element: HTMLElement) {
    const follow = (event: MouseEvent) => {
      const anchor = (event.target as Element | null)?.closest('a');
      if (anchor === null || anchor === undefined) return;
      event.preventDefault();
      // auxclick fires for the right button too, which opens no link.
      if (event.button > 1) return;
      const href = anchor.getAttribute('href') ?? '';
      const action = linkAction(href, settings.preferences);
      if (action === 'open') void api.openExternal(href);
      else if (action === 'ask') asking = { href, anchor };
    };
    element.addEventListener('click', follow);
    element.addEventListener('auxclick', follow);
    return () => {
      element.removeEventListener('click', follow);
      element.removeEventListener('auxclick', follow);
    };
  }
</script>

<!-- RenderedHtml from core's render_markdown: raw HTML shown as text, http and https links only. -->
<div class="markdown" class:nowrap={!wordWrap(settings.preferences)} {@attach guardLinks}>{@html html}</div>
{#if asking !== null}
  {@const { href, anchor } = asking}
  <LinkPrompt
    {href}
    onclose={async () => {
      // Read the anchor before clearing `asking`, and focus it only once the modal dialog has
      // left the page, because the page around an open modal dialog is inert.
      const link = anchor;
      asking = null;
      await tick();
      link.focus();
    }}
  />
{/if}

<style>
  .markdown {
    overflow-wrap: anywhere;
    line-height: 1.5;
  }
  .markdown :global(a) {
    color: var(--accent);
  }
  .markdown :global(pre) {
    padding: 8px;
    overflow: auto;
    white-space: pre-wrap;
    border-radius: 4px;
    background: var(--bg-chrome);
  }
  .markdown.nowrap :global(pre) {
    white-space: pre;
  }
  .markdown :global(code) {
    font-size: 12px;
  }
  .markdown :global(table) {
    border-collapse: collapse;
  }
  .markdown :global(th),
  .markdown :global(td) {
    padding: 2px 8px;
    border: 1px solid var(--border);
  }
  .markdown :global(blockquote) {
    margin: 0;
    padding-left: 10px;
    border-left: 3px solid var(--border);
    color: var(--text-muted);
  }
</style>
