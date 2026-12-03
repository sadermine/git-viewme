<script lang="ts">
  import * as api from '#lib/api.ts';
  import { opensOnGitHub } from '#lib/reader.ts';
  import { settings } from '#lib/settings.svelte.ts';
  import { wordWrap } from '#lib/settings.ts';
  import type { RenderedHtml } from '#lib/types.ts';

  let { html }: { html: RenderedHtml } = $props();

  /** A link in rendered Markdown never navigates the window: every anchor's default is canceled,
   *  and a GitHub link opens in the system browser. */
  function guardLinks(element: HTMLElement) {
    const follow = (event: MouseEvent) => {
      const anchor = (event.target as Element | null)?.closest('a');
      if (anchor === null || anchor === undefined) return;
      event.preventDefault();
      const href = anchor.getAttribute('href');
      if (href !== null && opensOnGitHub(href)) void api.openExternal(href);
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
