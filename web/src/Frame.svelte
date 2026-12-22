<script lang="ts">
  import { Handle, Position, type NodeProps } from '@xyflow/svelte';
  import type { FrameNode } from './lib/flow';

  let { data }: NodeProps<FrameNode> = $props();
</script>

<!-- The border of what is open. Lines that concern it as a whole end here. -->
<div class="frame">{data.name || 'Ohne Namen'}</div>

<Handle type="source" id="top" position={Position.Top} />
<Handle type="source" id="right" position={Position.Right} />
<Handle type="source" id="bottom" position={Position.Bottom} />
<Handle type="source" id="left" position={Position.Left} />

<style>
  .frame {
    width: 100%;
    height: 100%;
    padding: 0.75rem 1rem;
    border: 1.5px solid var(--line);
    border-radius: 8px;
    background: rgb(255 255 255 / 0.5);
    font-weight: 650;
    color: var(--ink-soft);
  }
</style>
