<script lang="ts">
  import type { ElementKind } from './lib/model';

  let { kind }: { kind: ElementKind | 'operation' } = $props();
</script>

<!-- Each icon is a small version of the shape that the element has in the diagram. -->
<svg viewBox="0 0 28 20" width="28" height="20" aria-hidden="true">
  {#if kind === 'actor'}
    <rect x="1" y="3" width="26" height="14" rx="7" />
  {:else if kind === 'ui'}
    <rect x="1" y="1" width="26" height="18" rx="2" />
    <path d="M1 6h26" />
  {:else if kind === 'service'}
    <rect class="solid" x="1" y="2" width="26" height="16" rx="2" />
  {:else if kind === 'datastore'}
    <path d="M3 4v12c0 4 22 4 22 0V4" />
    <ellipse cx="14" cy="4" rx="11" ry="3" />
  {:else if kind === 'external'}
    <rect x="1" y="2" width="26" height="16" rx="2" stroke-dasharray="3 2" />
  {:else if kind === 'module'}
    <rect x="1" y="2" width="26" height="16" rx="2" />
    <path stroke-width="3" d="M3 2v16" />
  {:else if kind === 'operation'}
    <rect x="1" y="4" width="26" height="12" rx="4" />
  {:else}
    <rect x="1" y="1" width="26" height="18" />
    <path d="M1 7h26M1 13h26M10 7v12" />
  {/if}
</svg>

<style>
  svg {
    flex: none;
    fill: var(--sheet);
    stroke: var(--ink);
    stroke-width: 1.5;
  }

  .solid {
    fill: var(--ink);
  }
</style>
