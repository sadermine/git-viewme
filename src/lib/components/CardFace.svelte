<script lang="ts">
  import type { Snippet } from 'svelte';
  import { settings } from '#lib/settings.svelte.ts';
  import { cardColumns } from '#lib/settings.ts';
  import type { Card } from '#lib/types.ts';

  // What a card shows in Lanes, Readiness and Graph alike, inside each mode's own <article>. The card
  // layout is read here and is not a prop, so no mode can draw a different one.
  let {
    card,
    onOpen,
    control,
    pills,
    faded = false,
  }: {
    card: Card;
    onOpen: (card: Card) => void;
    /** The mode's button that moves the card, or its lane name. Left out when there is none. */
    control?: Snippet;
    /** The mode's own pills. Left out when the card has none. */
    pills?: Snippet;
    /** Fades everything but the control, for a held card in Readiness. */
    faded?: boolean;
  } = $props();

  const columns = $derived(cardColumns(settings.preferences?.card_layout ?? 'stacked'));
  const stacked = $derived(columns.length === 1);
</script>

<!-- The parts render in cardColumns' order, so Tab follows what is on screen. -->
<div class="columns" class:stacked>
  {#each columns as parts, index (index)}
    <div class="column" class:main={parts.includes('open')}>
      {#each parts as part (part)}
        {#if part === 'open'}
          <button class="open" class:faded title={card.url} onclick={() => onOpen(card)}>
            {#if card.number !== null || (stacked && control !== undefined)}
              <span class="head">{card.number === null ? '' : `#${card.number}`}</span>
            {/if}
            <span class="title">{card.title}</span>
          </button>
        {:else if part === 'control'}
          {#if control !== undefined}<div class="control">{@render control()}</div>{/if}
        {:else if card.labels.length > 0}
          <div class="labels" class:faded>
            {#each card.labels as label (label)}<span class="label">{label}</span>{/each}
          </div>
        {/if}
      {/each}
    </div>
  {/each}
</div>
{#if card.parent !== null}
  <div class="parent" class:faded title="Parent: {card.parent.repository}#{card.parent.number} {card.parent.title}">
    ↳ #{card.parent.number} {card.parent.title}
  </div>
{/if}
{#if pills !== undefined}
  <div class="pills" class:faded>{@render pills()}</div>
{/if}

<style>
  /* Nothing here is positioned, so an open menu's containing block is the card. */
  .columns {
    display: flex;
    min-width: 0;
  }
  .column {
    flex: 2 1 0;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    padding: 8px;
  }
  .column.main {
    flex: 3 1 0;
    align-items: stretch;
    padding: 0;
  }
  /* The open button and the control share the first row, so the control is drawn over the right end
     of the button's head. A button cannot hold another. */
  .stacked .column {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 0;
  }
  .stacked .open,
  .stacked .control {
    grid-area: 1 / 1;
  }
  .open {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px 8px 6px;
    text-align: left;
  }
  /* As tall as the control beside it, so a card with no number keeps its title below the control. */
  .head,
  .control {
    display: flex;
    align-items: center;
    min-height: 21px;
  }
  .head {
    color: var(--text-muted);
    font-size: 12px;
  }
  .title {
    overflow-wrap: anywhere;
  }
  /* The z-index puts the control over a faded open button, which would otherwise take its clicks. */
  .control {
    z-index: 0;
    max-width: 100%;
  }
  /* Raised while focus is inside, so an open menu is over the rest of this card and the cards after it. */
  .control:focus-within {
    z-index: 1;
  }
  /* The width leaves the number its room; a longer lane name ends in an ellipsis. */
  .stacked .control {
    place-self: start end;
    max-width: 180px;
    margin: 8px 8px 0 0;
  }
  .labels {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .stacked .labels {
    padding: 0 8px 6px;
  }
  .label {
    padding: 0 6px;
    border: 1px solid var(--border);
    border-radius: 8px;
    font-size: 11px;
    color: var(--text-muted);
    overflow-wrap: anywhere;
  }
  .parent {
    padding: 0 8px 6px;
    overflow: hidden;
    color: var(--text-muted);
    font-size: 12px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .pills {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    padding: 0 8px 6px;
  }
  .faded {
    opacity: 62%;
  }
</style>
