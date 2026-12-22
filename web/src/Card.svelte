<script lang="ts">
  import { Handle, Position, type NodeProps } from '@xyflow/svelte';
  import { getContext } from 'svelte';
  import type { CardNode } from './lib/flow';
  import { MAX_ROWS, nameOf } from './lib/levels';
  import { KIND_NAMES } from './lib/model';
  import type { Mark } from './lib/progress';

  let { id, data, selected }: NodeProps<CardNode> = $props();
  const open = getContext<(id: string) => void>('open');
  const marks = getContext<() => Map<string, Mark>>('marks');
  const mark = $derived(marks().get(id));
  const card = $derived(data.card);
  const item = $derived(card.item);
  const kind = $derived(item.type === 'element' ? item.element.kind : item.type);
  const caption = $derived(
    item.type === 'element'
      ? `${KIND_NAMES[item.element.kind]}, ${id}`
      : item.type === 'operation'
        ? `Operation, ${id}`
        : 'Diese Software',
  );
</script>

<!-- The same is possible with the keyboard through the button in the inspector. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class={['card', kind, { selected, faded: data.faded, openable: card.openable }]}
  ondblclick={() => card.openable && open(id)}
  title={card.openable ? 'Doppelklick öffnet' : undefined}
>
  <div class="head">
    <strong>{nameOf(item) || 'Ohne Namen'}</strong>
    <span>{caption}</span>
    {#if card.contents}<span>{card.contents}</span>{/if}
  </div>
  {#if mark}<p class={['mark', mark.state]} title={mark.detail}>{mark.text}</p>{/if}
  {#if card.rows.length > 0}
    <table>
      <tbody>
        {#each card.rows.slice(0, MAX_ROWS) as row, index (index)}
          <tr>
            {#if row.type}<td>{row.name}</td><td>{row.type}</td>{:else}<td colspan="2">{row.name}</td>{/if}
          </tr>
        {/each}
        {#if card.rows.length > MAX_ROWS}
          <tr><td colspan="2" class="more">und {card.rows.length - MAX_ROWS} weitere</td></tr>
        {/if}
      </tbody>
    </table>
  {/if}
</div>

<!-- Lines may start and end at any handle, see ConnectionMode.Loose in Canvas.svelte. -->
<Handle type="source" id="top" position={Position.Top} />
<Handle type="source" id="right" position={Position.Right} />
<Handle type="source" id="bottom" position={Position.Bottom} />
<Handle type="source" id="left" position={Position.Left} />

<style>
  .card {
    position: relative;
    min-width: 9rem;
    max-width: 16rem;
    border: 1.5px solid var(--ink);
    border-radius: 4px;
    background: var(--sheet);
    line-height: 1.25;
  }

  .head {
    display: grid;
    gap: 0.1rem;
    padding: 0.6rem 0.9rem;
  }

  strong {
    font-size: 1rem;
    font-weight: 650;
    overflow-wrap: anywhere;
  }

  span {
    font-size: 0.8125rem;
    color: var(--ink-soft);
  }

  .mark {
    padding: 0.15rem 0.9rem;
    background: var(--grid);
    font-size: 0.8125rem;
    color: var(--ink);
    overflow-wrap: anywhere;
  }

  .mark.proven {
    background: var(--good);
    color: var(--sheet);
  }

  .mark.proven::before {
    content: '✓ ';
  }

  .mark.failed {
    background: var(--bad);
    font-weight: 600;
    color: var(--sheet);
  }

  .mark.failed::before {
    content: '✗ ';
  }

  .actor .mark {
    border-radius: 0 0 999px 999px;
  }

  .datastore .mark {
    margin-bottom: 0.6rem;
    text-align: center;
  }

  .selected {
    border-color: var(--mark);
    box-shadow: 0 0 0 3px var(--mark-soft);
  }

  .faded {
    opacity: 0.6;
  }

  .faded:hover,
  .faded.selected {
    opacity: 1;
  }

  .actor {
    border-radius: 999px;
    text-align: center;
  }

  .ui {
    border-top-width: 10px;
    border-radius: 6px;
  }

  .service,
  .system {
    background: var(--ink);
    color: var(--sheet);
  }

  .system .head {
    padding: 1.4rem 1.6rem;
  }

  .module {
    border-left-width: 8px;
  }

  .operation {
    border-width: 1px;
    border-radius: 10px;
  }

  .service span,
  .system span {
    color: #c3d1dc;
  }

  .external {
    border-style: dashed;
  }

  .datastore {
    border-radius: 50% / 14px;
  }

  .datastore .head {
    padding-block: 1.6rem 0.8rem;
    text-align: center;
  }

  .datastore::before {
    position: absolute;
    inset: -1.5px -1.5px auto;
    height: 28px;
    border: 1.5px solid;
    border-color: inherit;
    border-radius: 50%;
    content: '';
  }

  .entity {
    border-radius: 0;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.875rem;
  }

  td {
    padding: 0.2rem 0.9rem;
    border-top: 1px solid var(--line);
    overflow-wrap: anywhere;
  }

  td + td {
    padding-left: 0;
    color: var(--ink-soft);
  }

  .more {
    color: var(--ink-soft);
  }
</style>
