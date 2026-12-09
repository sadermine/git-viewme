<script lang="ts">
  import { tick } from 'svelte';
  import * as api from '#lib/api.ts';
  import { headingId } from '#lib/files.ts';
  import { linkAction } from '#lib/reader.ts';
  import { settings } from '#lib/settings.svelte.ts';
  import { wordWrap } from '#lib/settings.ts';
  import type { RenderedHtml } from '#lib/types.ts';
  import LinkPrompt from './LinkPrompt.svelte';

  let { html, openInApp }: { html: RenderedHtml; openInApp?: (href: string) => boolean } = $props();

  /** The link the Ask first dialog is asking about, and the anchor that gets the focus back. */
  let asking = $state<{ href: string; anchor: HTMLAnchorElement } | null>(null);

  /** A link in rendered Markdown never navigates the window: every anchor's default is canceled.
   *  A `#` link scrolls to its heading in this block, a link `openInApp` takes opens in the app, and
   *  `linkAction` decides whether any other opens in the system browser, asks first or does nothing. */
  function guardLinks(element: HTMLElement) {
    const follow = (event: MouseEvent) => {
      const anchor = (event.target as Element | null)?.closest('a');
      if (anchor === null || anchor === undefined) return;
      event.preventDefault();
      // auxclick fires for the right button too, which opens no link.
      if (event.button > 1) return;
      const href = anchor.getAttribute('href');
      if (href === null) return;
      const id = headingId(href);
      if (id !== null) {
        // Compared, never built into a selector, so the fragment cannot change what is matched.
        Array.from(element.querySelectorAll('[id]'))
          .find((heading) => heading.id === id)
          ?.scrollIntoView();
        return;
      }
      if (openInApp?.(href) === true) return;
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

<!-- RenderedHtml from core's render_markdown, render_markdown_file or render_markdown_file_with:
     raw HTML shown as text, and no link but http, https, a `#` heading or, in a file, a resolved
     GitHub address. The one image is a file's image from its own repository, an <img> whose source
     is a `data:` URL core built by render_markdown_file_with. -->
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
  .markdown :global(img) {
    max-width: 100%;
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
