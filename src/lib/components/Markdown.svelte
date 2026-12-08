<script lang="ts">
  import * as api from '#lib/api.ts';
  import { headingId } from '#lib/files.ts';
  import { opensOnGitHub } from '#lib/reader.ts';
  import { settings } from '#lib/settings.svelte.ts';
  import { wordWrap } from '#lib/settings.ts';
  import type { RenderedHtml } from '#lib/types.ts';

  let { html, openInApp }: { html: RenderedHtml; openInApp?: (href: string) => boolean } = $props();

  /** A link in rendered Markdown never navigates the window: every anchor's default is canceled.
   *  A `#` link scrolls to its heading in this block, a link `openInApp` takes opens in the app, and
   *  any other GitHub link opens in the system browser. */
  function guardLinks(element: HTMLElement) {
    const follow = (event: MouseEvent) => {
      const anchor = (event.target as Element | null)?.closest('a');
      if (anchor === null || anchor === undefined) return;
      event.preventDefault();
      const href = anchor.getAttribute('href');
      if (href === null) return;
      const id = headingId(href);
      if (id !== null) {
        // Compared, never built into a selector, so the fragment cannot change what is matched.
        Array.from(element.querySelectorAll('[id]'))
          .find((heading) => heading.id === id)
          ?.scrollIntoView();
      } else if (openInApp?.(href) !== true && opensOnGitHub(href)) {
        void api.openExternal(href);
      }
    };
    element.addEventListener('click', follow);
    element.addEventListener('auxclick', follow);
    return () => {
      element.removeEventListener('click', follow);
      element.removeEventListener('auxclick', follow);
    };
  }
</script>

<!-- RenderedHtml from core's render_markdown or render_markdown_file: raw HTML shown as text, and no
     link but http, https, a `#` heading or, in a file, a resolved GitHub address. -->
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
