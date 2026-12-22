<script lang="ts">
  import { SvelteFlowProvider } from '@xyflow/svelte';
  import { onDestroy } from 'svelte';
  import type { StoredDesign } from './lib/api';
  import {
    CONTEXT,
    LEVELS,
    addableKinds,
    canOpen,
    chain,
    isDetail,
    levelOf,
    pathTo,
    placeExists,
    sceneAt,
  } from './lib/levels';
  import {
    KIND_NAMES,
    SYSTEM,
    addView,
    canContain,
    indexOf,
    updateElement,
    type Element,
  } from './lib/model';
  import { DesignStore, type SaveState } from './lib/store.svelte';
  import Canvas from './Canvas.svelte';
  import Detail from './Detail.svelte';
  import Inspector from './Inspector.svelte';
  import KindIcon from './KindIcon.svelte';
  import Login from './Login.svelte';
  import RulesDialog from './RulesDialog.svelte';
  import ShareDialog from './ShareDialog.svelte';

  let {
    stored,
    onclose,
  }: {
    stored: StoredDesign;
    /** Missing for visitors with a public link, who have no list to go back to. */
    onclose?: () => void;
  } = $props();

  const SAVE_TEXTS: Record<SaveState, string> = {
    saved: 'Gespeichert',
    pending: 'Wird gespeichert',
    failed: 'Nicht gespeichert, neuer Versuch folgt',
    conflict: 'Nicht gespeichert',
    'signed-out': 'Nicht gespeichert',
    'no-access': 'Nicht gespeichert',
  };

  // The parent creates a new editor for every design it opens.
  // svelte-ignore state_referenced_locally
  const store = new DesignStore(stored);
  // svelte-ignore state_referenced_locally
  const mayShare = stored.access === 'owner' || stored.access === 'manager';
  let sharing = $state(false);
  let showingRules = $state(false);
  let canvas = $state<Canvas>();
  let selection = $state.raw<string[]>([]);

  const design = $derived(store.design);
  const fromAddress = () => location.hash.split('/')[1] ?? '';
  // An empty software starts with the question who uses it, everything else with its parts.
  // svelte-ignore state_referenced_locally
  const start = design.elements.some((element) => !['actor', 'external'].includes(element.kind))
    ? SYSTEM
    : CONTEXT;
  let chosen = $state.raw([start, fromAddress()]);

  // The chosen place can disappear, for example by deleting it. Then the nearest one around it opens.
  const place = $derived(chosen.findLast((candidate) => placeExists(design, candidate)) ?? CONTEXT);
  const path = $derived(pathTo(design, place));
  const level = $derived(levelOf(design, place));
  const detail = $derived(isDetail(design, place));
  const view = $derived(design.views.find(({ id }) => id === place));
  const freeViews = $derived(design.views.filter(({ scope }) => !scope));
  const opened = $derived(indexOf(design).elements.get(place));

  // Without a selection the inspector shows what is open.
  const inspected = $derived(selection.length > 0 && !detail ? selection : [place]);

  /** Existing elements that can be used here, with what a click on them does. */
  const offer = $derived.by((): { title: string; elements: Element[]; use: (id: string) => void } => {
    if (store.readonly) return { title: '', elements: [], use: () => {} };
    if (view) {
      const shown = new Set(view.nodes.map((node) => node.element));
      return {
        title: 'Nicht in dieser Ansicht',
        elements: design.elements.filter((element) => !shown.has(element.id)),
        use: (id) => canvas?.show(id),
      };
    }
    if (!opened || detail) return { title: '', elements: [], use: () => {} };
    const scene = sceneAt(design, place);
    const shown = new Set([...scene.around.map(({ id }) => id), ...chain(design, place)]);
    return {
      title: 'Zum Verbinden dazuholen',
      elements: design.elements.filter(
        ({ id, kind, parent }) => !shown.has(id) && !parent && kind !== 'entity' && kind !== 'module',
      ),
      use: (id) => canvas?.pull(id),
    };
  });
  const kinds = $derived(store.readonly ? [] : addableKinds(design, place));
  const homeless = $derived(
    view ? [] : design.elements.filter(({ kind, parent }) => !parent && (kind === 'entity' || kind === 'module')),
  );

  function go(id: string) {
    if (!placeExists(design, id)) return;
    chosen = [start, ...pathTo(design, id), id];
    selection = [];
    if (fromAddress() !== id) history.pushState(null, '', `#${store.id}/${id}`);
  }

  function followAddress() {
    const id = fromAddress();
    chosen = [start, ...(placeExists(design, id) ? pathTo(design, id) : []), id];
    selection = [];
  }

  function nameOf(id: string): string {
    if (id === CONTEXT) return LEVELS[0].name;
    const { elements, operations } = indexOf(design);
    const name = id === SYSTEM ? design.project.name : (elements.get(id) ?? operations.get(id)?.operation)?.name;
    return name || 'Ohne Namen';
  }

  /** Puts an element without a place into what is open, or opens it where that is not possible. */
  function settle(element: Element) {
    if (!store.readonly && opened && canContain(opened.kind, element.kind)) {
      store.change(updateElement(design, element.id, { parent: opened.id }));
    } else if (canOpen(design, element.id)) go(element.id);
  }

  function createView() {
    const [next, id] = addView(design);
    store.change(next);
    go(id);
  }

  async function close() {
    await store.flush();
    if (store.saveState === 'saved' || confirm(`${store.saveError} Ohne Speichern verlassen?`)) {
      onclose?.();
    }
  }

  function handleKey(event: KeyboardEvent) {
    const typing = (event.target as HTMLElement).closest('input, textarea, select');
    if (typing || !(event.ctrlKey || event.metaKey)) return;
    const key = event.key.toLowerCase();
    if (key === 'z') event.shiftKey ? store.redo() : store.undo();
    else if (key === 'y') store.redo();
    else return;
    event.preventDefault();
  }

  function warnAboutUnsaved(event: BeforeUnloadEvent) {
    if (store.saveState !== 'saved') event.preventDefault();
  }

  onDestroy(() => {
    void store.flush().finally(() => store.dispose());
  });
</script>

<svelte:window onkeydown={handleKey} onbeforeunload={warnAboutUnsaved} onpopstate={followAddress} />
<svelte:head><title>{design.project.name || 'Ohne Namen'} | System Designer</title></svelte:head>

<div class="editor">
  <header>
    {#if onclose}
      <button class="button quiet" onclick={close}>Alle Entwürfe</button>
    {/if}
    <nav class="path" aria-label="Ebenen">
      <ol>
        {#each path as id (id)}
          <li>
            <button class="view" aria-current={id === place ? 'page' : undefined} onclick={() => go(id)}
              >{nameOf(id)}</button
            >
          </li>
        {/each}
      </ol>
    </nav>
    <nav class="views" aria-label="Eigene Ansichten">
      {#each freeViews as item (item.id)}
        <button
          class="view"
          aria-current={item.id === place ? 'page' : undefined}
          onclick={() => go(item.id)}>{item.name || 'Ohne Namen'}</button
        >
      {/each}
      {#if !store.readonly}
        <button class="view" onclick={createView}>Neue Ansicht</button>
      {/if}
    </nav>
    {#if store.readonly}
      <span class="save">Nur lesen</span>
    {:else}
      <span
        class={['save', { error: store.saveState !== 'saved' && store.saveError }]}
        role="status"
      >
        {SAVE_TEXTS[store.saveState]}
      </span>
      <button class="button" onclick={() => store.undo()} disabled={!store.canUndo}>Rückgängig</button>
      <button class="button" onclick={() => store.redo()} disabled={!store.canRedo}>Wiederholen</button>
    {/if}
    {#if !store.readonly || design.rules?.length}
      <button class="button" onclick={() => (showingRules = true)}>
        Regeln{design.rules?.length ? ` (${design.rules.length})` : ''}
      </button>
    {/if}
    {#if mayShare}
      <button class="button" onclick={() => (sharing = true)}>Teilen</button>
    {/if}
  </header>

  {#if store.saveState === 'conflict'}
    <div class="notice" role="alert">
      <p>Dieser Entwurf wurde inzwischen in einem anderen Fenster oder von jemand anderem geändert. Welche Fassung soll gelten?</p>
      <button class="button" onclick={() => location.reload()}>Andere Fassung laden</button>
      <button class="button" onclick={() => store.overwrite()}>Diese Fassung speichern</button>
    </div>
  {/if}

  {#if store.saveState === 'no-access'}
    <div class="notice" role="alert">
      <p>
        Du darfst diesen Entwurf nicht mehr bearbeiten, oder er wurde gelöscht. Deine letzten
        Änderungen sind nicht gespeichert.
      </p>
    </div>
  {/if}

  <aside class="palette">
    <div class="level">
      {#if level}
        <strong>{LEVELS[level - 1]!.name}</strong>
        <span>Ebene {level} von {LEVELS.length}</span>
        <p>{LEVELS[level - 1]!.question}</p>
      {:else}
        <strong>Eigene Ansicht</strong>
        <p>Frei zusammengestellt aus allen Ebenen.</p>
      {/if}
    </div>
    {#if !detail}
      {#if kinds.length > 0}<h2>Hinzufügen</h2>{/if}
      {#each kinds as kind (kind)}
        <button
          class="kind"
          draggable="true"
          ondragstart={(event) => event.dataTransfer?.setData('text/plain', kind)}
          onclick={() => canvas?.add(kind)}
        >
          <KindIcon {kind} />{kind === 'operation' ? 'Operation' : KIND_NAMES[kind]}
        </button>
      {/each}
    {/if}
    {#if homeless.length > 0}
      <h2>Noch nicht zugeordnet</h2>
      {#each homeless as element (element.id)}
        <button class="kind" onclick={() => settle(element)}>
          <KindIcon kind={element.kind} />{element.name || element.id}
        </button>
      {/each}
    {/if}
    {#if offer.elements.length > 0}
      <h2>{offer.title}</h2>
      {#each offer.elements as element (element.id)}
        <button class="kind" onclick={() => offer.use(element.id)}>
          <KindIcon kind={element.kind} />{element.name || element.id}
        </button>
      {/each}
    {/if}
  </aside>

  <main>
    {#if detail}
      {#key place}<Detail {store} {place} onopen={go} />{/key}
    {:else}
      {#key place}
        <SvelteFlowProvider>
          <Canvas bind:this={canvas} bind:selection {store} {place} onopen={go} />
        </SvelteFlowProvider>
      {/key}
      {#if (view ? view.nodes : sceneAt(design, place).inside).length === 0}
        <p class="empty">
          {#if store.readonly}
            Hier ist noch nichts eingezeichnet.
          {:else}
            Klicke links auf einen Baustein oder ziehe ihn hierher. Verbinde zwei Bausteine, indem du
            am Rand des einen beginnst und zum anderen ziehst.
          {/if}
        </p>
      {/if}
    {/if}
  </main>

  <aside class="inspector">
    <Inspector {store} {view} {place} selection={inspected} onopen={go} />
  </aside>

  {#if showingRules}<RulesDialog {store} onclose={() => (showingRules = false)} />{/if}

  {#if sharing}<ShareDialog id={store.id} onclose={() => (sharing = false)} />{/if}

  {#if store.saveState === 'signed-out'}
    <div class="overlay" role="dialog" aria-modal="true" aria-label="Erneut anmelden">
      <Login
        hint="Deine Anmeldung ist abgelaufen. Der Entwurf bleibt offen und wird danach gespeichert."
        onsuccess={() => store.flush()}
      />
    </div>
  {/if}
</div>

<style>
  .editor {
    display: grid;
    grid-template:
      'header header header' auto
      'notice notice notice' auto
      'palette canvas inspector' minmax(0, 1fr)
      / 12.5rem minmax(0, 1fr) 20rem;
    height: 100dvh;
  }

  header {
    grid-area: header;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
    padding: 0.5rem 0.75rem;
    border-bottom: 1px solid var(--line);
    background: var(--sheet);
  }

  nav {
    display: flex;
    gap: 0.25rem;
    overflow-x: auto;
  }

  .path ol {
    display: flex;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .path li {
    display: flex;
    align-items: center;
  }

  .path li + li::before {
    color: var(--ink-soft);
    content: '›';
  }

  .views {
    flex: 1;
    padding-left: 0.75rem;
    border-left: 1px solid var(--line);
  }

  .view {
    padding: 0.35rem 0.6rem;
    border: 0;
    border-bottom: 2px solid transparent;
    background: none;
    color: var(--ink-soft);
    white-space: nowrap;
    cursor: pointer;
  }

  .view:hover,
  .view[aria-current] {
    color: var(--ink);
  }

  .view[aria-current] {
    border-color: var(--mark);
    font-weight: 600;
  }

  .view:focus-visible {
    outline-offset: -2px;
  }

  .save {
    font-size: 0.875rem;
    color: var(--ink-soft);
  }

  .save.error {
    color: var(--mark);
  }

  .notice {
    grid-area: notice;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.75rem;
    padding: 0.5rem 1.25rem;
    background: var(--mark-soft);
  }

  .palette,
  .inspector {
    overflow-y: auto;
    padding: 1rem;
    background: var(--sheet);
  }

  .palette {
    grid-area: palette;
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    padding-inline: 0.5rem;
    border-right: 1px solid var(--line);
  }

  .level {
    display: grid;
    padding: 0 0.5rem 0.75rem;
  }

  .level strong {
    font-size: 1.125rem;
  }

  .level :is(span, p) {
    font-size: 0.875rem;
    color: var(--ink-soft);
  }

  .level p {
    margin-top: 0.35rem;
  }

  .palette h2 {
    padding: 0 0.5rem 0.25rem;
    font-size: 0.875rem;
    font-weight: 400;
    color: var(--ink-soft);
  }

  .kind + h2 {
    margin-top: 1rem;
  }

  .kind {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.45rem 0.5rem;
    border: 0;
    border-radius: 4px;
    background: none;
    text-align: left;
    overflow-wrap: anywhere;
    cursor: grab;
  }

  .kind:hover {
    background: var(--paper);
  }

  main {
    grid-area: canvas;
    position: relative;
  }

  .empty {
    position: absolute;
    top: 35%;
    left: 50%;
    width: min(24rem, 80%);
    transform: translateX(-50%);
    text-align: center;
    color: var(--ink-soft);
    pointer-events: none;
  }

  .inspector {
    grid-area: inspector;
    border-left: 1px solid var(--line);
  }

  .overlay {
    position: fixed;
    inset: 0;
    z-index: 10;
    display: grid;
    place-content: center;
    padding: 1rem;
    background: rgb(237 242 246 / 0.96);
  }

  @media (max-width: 60rem) {
    .editor {
      grid-template:
        'header' auto
        'notice' auto
        'palette' auto
        'canvas' minmax(0, 3fr)
        'inspector' minmax(0, 2fr)
        / minmax(0, 1fr);
    }

    .palette {
      flex-direction: row;
      align-items: center;
      overflow: auto hidden;
      padding-block: 0.25rem;
      border-right: 0;
      border-bottom: 1px solid var(--line);
    }

    .level {
      flex: none;
      padding-bottom: 0;
    }

    .level p {
      display: none;
    }

    .palette h2 {
      flex: none;
      margin: 0;
      padding-bottom: 0;
    }

    .kind {
      flex: none;
      overflow-wrap: normal;
    }

    nav {
      flex-basis: 100%;
      order: 1;
    }

    .views {
      padding-left: 0;
      border-left: 0;
    }

    .save {
      margin-left: auto;
    }

    .inspector {
      border-top: 1px solid var(--line);
      border-left: 0;
    }
  }
</style>
