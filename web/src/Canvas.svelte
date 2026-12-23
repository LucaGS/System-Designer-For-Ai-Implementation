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
  import { setContext, untrack } from 'svelte';
  import Card from './Card.svelte';
  import Frame from './Frame.svelte';
  import { toEdges, toNodes, type DiagramNode, type RelationEdge } from './lib/flow';
  import { addableKinds, sceneAt } from './lib/levels';
  import {
    addElement,
    addOperation,
    addRelation,
    arrangeScope,
    placeInView,
    removeItems,
    type Design,
    type ElementKind,
    type Position,
  } from './lib/model';
  import type { DesignStore } from './lib/store.svelte';

  let {
    store,
    place,
    onopen,
    selection = $bindable(),
  }: {
    store: DesignStore;
    place: string;
    onopen: (id: string) => void;
    /** Elements, operations and relations. A line that sums up relations selects all of them. */
    selection: string[];
  } = $props();

  setContext('open', (id: string) => onopen(id));

  const nodeTypes: NodeTypes = { card: Card, frame: Frame };
  const NEW_CARD = { width: 180, height: 80, gap: 24 };

  const flow = useSvelteFlow<DiagramNode, RelationEdge>();
  let container: HTMLElement;
  let nodes = $state.raw<DiagramNode[]>([]);
  let edges = $state.raw<RelationEdge[]>([]);
  let pulled = $state.raw<string[]>([]);

  const isView = $derived(place.startsWith('VIEW-'));
  const scene = $derived(sceneAt(store.design, place, pulled));

  // The design is the source of truth. The diagram only owns selection, sizes and a running drag.
  $effect.pre(() => {
    const current = scene;
    untrack(() => {
      nodes = toNodes(current, nodes, store.readonly);
      edges = toEdges(store.design, current, edges);
    });
  });

  export function select(id: string) {
    nodes = nodes.map((node) =>
      !!node.selected === (node.id === id) ? node : { ...node, selected: node.id === id },
    );
    edges = edges.map((edge) =>
      !!edge.selected === (edge.id === id) ? edge : { ...edge, selected: edge.id === id },
    );
  }

  export function add(kind: ElementKind | 'operation', screenPosition?: Position) {
    const position = freePosition(screenPosition);
    const [design, id] =
      kind === 'operation'
        ? addOperation(store.design, place)
        : addElement(store.design, kind, isView ? undefined : place);
    store.change(withPositions(design, new Map([[id, position]])));
    queueMicrotask(() => select(id));
  }

  /** Adds an existing element to a free view. */
  export function show(elementId: string) {
    store.change(withPositions(store.design, new Map([[elementId, freePosition()]])));
    queueMicrotask(() => select(elementId));
  }

  /** Brings everything into view, once new cards have been measured. */
  export function fit() {
    setTimeout(() => void flow.fitView({ maxZoom: 1, padding: '10%', duration: 200 }), 100);
  }

  /** Selects a card and brings it to a readable size, also right after the diagram has opened. */
  export function focus(id: string) {
    select(id);
    setTimeout(() => void flow.fitView({ nodes: [{ id }], maxZoom: 1, padding: '10%', duration: 200 }), 100);
  }

  /** Shows a neighbour that is not connected yet, so that a line can be drawn to it. */
  export function pull(elementId: string) {
    pulled = [...pulled, elementId];
    queueMicrotask(() => {
      select(elementId);
      void flow.fitView({ maxZoom: 1, padding: '10%', duration: 200 });
    });
  }

  function withPositions(design: Design, changed: Map<string, Position>): Design {
    if (isView) return placeInView(design, place, changed);
    // Only what lies inside has a position of its own. Neighbours follow the frame.
    const inside = sceneAt(design, place).inside.map(({ id }) => id);
    const known = new Map<string, Position>(scene.inside.map((card) => [card.id, card]));
    const positions = inside.flatMap((id) => {
      const position = changed.get(id) ?? known.get(id);
      return position ? [[id, position] as const] : [];
    });
    return positions.length > 0 ? arrangeScope(design, place, new Map(positions)) : design;
  }

  /** The given position, or a free place in the middle of the diagram. */
  function freePosition(screenPosition?: Position): Position {
    if (screenPosition) return flow.screenToFlowPosition(screenPosition);
    const box = container.getBoundingClientRect();
    const position = flow.screenToFlowPosition({
      x: box.x + box.width / 2 - 80,
      y: box.y + box.height / 2 - 30,
    });
    const cards = [...scene.inside, ...scene.around];
    const covered = () =>
      cards.find(
        (card) =>
          position.x < card.x + card.width &&
          card.x < position.x + NEW_CARD.width &&
          position.y < card.y + card.height &&
          card.y < position.y + NEW_CARD.height,
      );
    for (let card = covered(); card; card = covered()) position.y = card.y + card.height + NEW_CARD.gap;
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

  function finishDrag({ nodes: dragged }: { nodes: DiagramNode[] }) {
    const positions = new Map(dragged.map((node) => [node.id, node.position]));
    if (positions.size > 0) store.change(withPositions(store.design, positions));
  }

  function drop(event: DragEvent) {
    const kind = addableKinds(store.design, place).find(
      (name) => name === event.dataTransfer?.getData('text/plain'),
    );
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
    deleteKey={store.readonly ? null : ['Backspace', 'Delete']}
    isValidConnection={({ source, target }) => source !== target}
    onbeforeconnect={connect}
    onnodedragstop={finishDrag}
    onselectiondragstop={(_event, dragged) => finishDrag({ nodes: dragged })}
    onselectionchange={(selected) =>
      (selection = [
        ...selected.nodes.map(({ id }) => id),
        ...selected.edges.flatMap((edge) => edge.data!.relations.map(({ id }) => id)),
      ])}
    zoomOnDoubleClick={false}
    onbeforedelete={async ({ nodes, edges }) => {
      store.change(removeItems(store.design, [...nodes, ...edges].map(({ id }) => id)));
      return false;
    }}
  >
    <Background variant={BackgroundVariant.Lines} gap={24} lineWidth={1} />
    <Controls showLock={false} />
    <MiniMap pannable zoomable width={160} height={110} nodeColor={(node) => (node.type === 'frame' ? 'transparent' : 'var(--ink-soft)')} />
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

  .canvas :global(.svelte-flow__edge.derived .svelte-flow__edge-path) {
    stroke-dasharray: 6 4;
  }

  .canvas :global(.svelte-flow__node-frame) {
    pointer-events: none !important;
  }

  .canvas :global(.svelte-flow__handle) {
    width: 10px;
    height: 10px;
    border: 2px solid var(--sheet);
    background: var(--mark);
    opacity: 0;
  }

  .canvas :global(.svelte-flow__node:is(:hover, :focus-visible, .selected) .svelte-flow__handle.connectable),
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
    .canvas :global(.svelte-flow__handle.connectable) {
      width: 16px;
      height: 16px;
      opacity: 1;
    }
  }
</style>
