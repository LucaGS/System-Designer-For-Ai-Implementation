<script lang="ts">
  import {
    Background,
    BackgroundVariant,
    ConnectionMode,
    Controls,
    MiniMap,
    SvelteFlow,
    useSvelteFlow,
    type Connection,
    type NodeTypes,
  } from '@xyflow/svelte';
  import { untrack } from 'svelte';
  import ElementCard from './ElementCard.svelte';
  import { toEdges, toNodes, type ElementNode, type RelationEdge } from './lib/flow';
  import {
    ELEMENT_KINDS,
    addElement,
    addRelation,
    moveElements,
    removeItems,
    showInView,
    type ElementKind,
    type Position,
  } from './lib/model';
  import type { DesignStore } from './lib/store.svelte';

  let {
    store,
    viewId,
    selection = $bindable(),
  }: { store: DesignStore; viewId: string; selection: string[] } = $props();

  const nodeTypes: NodeTypes = { element: ElementCard };
  const NEW_ELEMENT_OFFSET = 32;

  const flow = useSvelteFlow<ElementNode, RelationEdge>();
  let container: HTMLElement;
  let nodes = $state.raw<ElementNode[]>([]);
  let edges = $state.raw<RelationEdge[]>([]);

  // The design is the source of truth. The diagram only owns selection, sizes and a running drag.
  $effect.pre(() => {
    const design = store.design;
    const view = design.views.find((candidate) => candidate.id === viewId);
    if (!view) return;
    untrack(() => {
      nodes = toNodes(design, view, nodes);
      edges = toEdges(design, view, edges);
    });
  });

  export function select(id: string) {
    nodes = nodes.map((node) =>
      node.selected === (node.id === id) ? node : { ...node, selected: node.id === id },
    );
    edges = edges.map((edge) =>
      edge.selected === (edge.id === id) ? edge : { ...edge, selected: edge.id === id },
    );
  }

  export function add(kind: ElementKind, screenPosition?: Position) {
    const [design, id] = addElement(store.design, viewId, kind, freePosition(screenPosition));
    store.change(design);
    queueMicrotask(() => select(id));
  }

  export function show(elementId: string) {
    store.change(showInView(store.design, viewId, elementId, freePosition()));
    queueMicrotask(() => select(elementId));
  }

  /** The given position or the middle of the diagram, moved aside while an element is already there. */
  function freePosition(screenPosition?: Position): Position {
    const box = container.getBoundingClientRect();
    const position = flow.screenToFlowPosition(
      screenPosition ?? { x: box.x + box.width / 2 - 80, y: box.y + box.height / 2 - 30 },
    );
    const taken = ({ position: { x, y } }: ElementNode) =>
      Math.abs(x - position.x) < NEW_ELEMENT_OFFSET / 2 &&
      Math.abs(y - position.y) < NEW_ELEMENT_OFFSET / 2;
    while (nodes.some(taken)) {
      position.x += NEW_ELEMENT_OFFSET;
      position.y += NEW_ELEMENT_OFFSET;
    }
    return position;
  }

  function connect({ source, target }: Connection): false {
    const result = addRelation(store.design, source, target);
    if (result) {
      const [design, id] = result;
      store.change(design);
      queueMicrotask(() => select(id));
    }
    // The effect above adds the line, so the diagram must not add its own.
    return false;
  }

  function finishDrag({ nodes: dragged }: { nodes: ElementNode[] }) {
    const positions = new Map(dragged.map((node) => [node.id, node.position]));
    if (positions.size > 0) store.change(moveElements(store.design, viewId, positions));
  }

  function drop(event: DragEvent) {
    const kind = ELEMENT_KINDS.find((name) => name === event.dataTransfer?.getData('text/plain'));
    if (!kind) return;
    event.preventDefault();
    add(kind, { x: event.clientX, y: event.clientY });
  }
</script>

<div
  class="canvas"
  bind:this={container}
  role="application"
  aria-label="Diagramm"
  ondragover={(event) => event.preventDefault()}
  ondrop={drop}
>
  <SvelteFlow
    bind:nodes
    bind:edges
    {nodeTypes}
    connectionMode={ConnectionMode.Loose}
    onlyRenderVisibleElements
    fitView
    fitViewOptions={{ maxZoom: 1, padding: '10%' }}
    minZoom={0.05}
    deleteKey={['Backspace', 'Delete']}
    isValidConnection={({ source, target }) => source !== target}
    onbeforeconnect={connect}
    onnodedragstop={finishDrag}
    onselectiondragstop={(_event, dragged) => finishDrag({ nodes: dragged })}
    onselectionchange={(selected) =>
      (selection = [...selected.nodes, ...selected.edges].map(({ id }) => id))}
    onbeforedelete={async ({ nodes, edges }) => {
      store.change(removeItems(store.design, [...nodes, ...edges].map(({ id }) => id)));
      return false;
    }}
  >
    <Background variant={BackgroundVariant.Lines} gap={24} lineWidth={1} />
    <Controls showLock={false} />
    <MiniMap pannable zoomable width={160} height={110} nodeColor="var(--ink-soft)" />
  </SvelteFlow>
</div>

<style>
  .canvas {
    height: 100%;
    --xy-background-color: var(--paper);
    --xy-background-pattern-color: var(--grid);
    --xy-edge-stroke: var(--ink-soft);
    --xy-edge-stroke-selected: var(--mark);
    --xy-edge-stroke-width: 1.5;
    --xy-edge-label-background-color: var(--paper);
    --xy-edge-label-color: var(--ink);
    --xy-connectionline-stroke: var(--mark);
    --xy-connectionline-stroke-width: 2;
  }

  .canvas :global(.svelte-flow__edge-label) {
    font-size: 0.8125rem;
  }

  .canvas :global(.svelte-flow__handle) {
    width: 10px;
    height: 10px;
    border: 2px solid var(--sheet);
    background: var(--mark);
    opacity: 0;
  }

  .canvas :global(.svelte-flow__node:is(:hover, :focus-visible, .selected) .svelte-flow__handle),
  .canvas :global(.svelte-flow__handle.connectingto) {
    opacity: 1;
  }

  @media (max-width: 60rem) {
    .canvas :global(.svelte-flow__minimap) {
      display: none;
    }
  }

  /* Touch screens have no hover, so the handles stay visible there. */
  @media (hover: none) {
    .canvas :global(.svelte-flow__handle) {
      width: 16px;
      height: 16px;
      opacity: 1;
    }
  }
</style>
