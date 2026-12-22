<script lang="ts">
  import { SvelteFlowProvider } from '@xyflow/svelte';
  import { onDestroy } from 'svelte';
  import type { StoredDesign } from './lib/api';
  import { ELEMENT_KINDS, KIND_NAMES, addView } from './lib/model';
  import { DesignStore, type SaveState } from './lib/store.svelte';
  import Canvas from './Canvas.svelte';
  import Inspector from './Inspector.svelte';
  import KindIcon from './KindIcon.svelte';
  import Login from './Login.svelte';

  let { stored, onclose }: { stored: StoredDesign; onclose: () => void } = $props();

  const SAVE_TEXTS: Record<SaveState, string> = {
    saved: 'Gespeichert',
    pending: 'Wird gespeichert',
    failed: 'Nicht gespeichert, neuer Versuch folgt',
    conflict: 'Nicht gespeichert',
    'signed-out': 'Nicht gespeichert',
  };

  // The parent creates a new editor for every design it opens.
  // svelte-ignore state_referenced_locally
  const store = new DesignStore(stored);
  let canvas = $state<Canvas>();
  let selection = $state.raw<string[]>([]);
  let chosenView = $state('');

  const design = $derived(store.design);
  // The chosen view can disappear, for example by undoing its creation.
  const view = $derived(design.views.find(({ id }) => id === chosenView) ?? design.views[0]);
  const hidden = $derived.by(() => {
    const shown = new Set(view?.nodes.map((node) => node.element));
    return design.elements.filter((element) => !shown.has(element.id));
  });

  function createView() {
    const [next, id] = addView(design);
    store.change(next);
    chosenView = id;
  }

  async function close() {
    await store.flush();
    if (store.saveState === 'saved' || confirm(`${store.saveError} Ohne Speichern verlassen?`)) {
      onclose();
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

<svelte:window onkeydown={handleKey} onbeforeunload={warnAboutUnsaved} />
<svelte:head><title>{design.project.name || 'Ohne Namen'} | System Designer</title></svelte:head>

<div class="editor">
  <header>
    <button class="button quiet" onclick={close}>Alle Entwürfe</button>
    <h1>{design.project.name || 'Ohne Namen'}</h1>
    <nav aria-label="Ansichten">
      {#each design.views as item (item.id)}
        <button
          class="view"
          aria-current={item === view ? 'page' : undefined}
          onclick={() => (chosenView = item.id)}>{item.name || 'Ohne Namen'}</button
        >
      {/each}
      <button class="view" onclick={createView}>Neue Ansicht</button>
    </nav>
    <span
      class={['save', { error: store.saveState !== 'saved' && store.saveError }]}
      role="status"
    >
      {SAVE_TEXTS[store.saveState]}
    </span>
    <button class="button" onclick={() => store.undo()} disabled={!store.canUndo}>Rückgängig</button>
    <button class="button" onclick={() => store.redo()} disabled={!store.canRedo}>Wiederholen</button>
  </header>

  {#if store.saveState === 'conflict'}
    <div class="notice" role="alert">
      <p>Dieser Entwurf wurde in einem anderen Fenster geändert. Welche Fassung soll gelten?</p>
      <button class="button" onclick={() => location.reload()}>Andere Fassung laden</button>
      <button class="button" onclick={() => store.overwrite()}>Diese Fassung speichern</button>
    </div>
  {/if}

  {#if view}
    <aside class="palette">
      <h2>Hinzufügen</h2>
      {#each ELEMENT_KINDS as kind (kind)}
        <button
          class="kind"
          draggable="true"
          ondragstart={(event) => event.dataTransfer?.setData('text/plain', kind)}
          onclick={() => canvas?.add(kind)}
        >
          <KindIcon {kind} />{KIND_NAMES[kind]}
        </button>
      {/each}
      {#if hidden.length > 0}
        <h2>Nicht in dieser Ansicht</h2>
        {#each hidden as element (element.id)}
          <button class="kind" onclick={() => canvas?.show(element.id)}>
            <KindIcon kind={element.kind} />{element.name || element.id}
          </button>
        {/each}
      {/if}
    </aside>

    <main>
      {#key view.id}
        <SvelteFlowProvider>
          <Canvas bind:this={canvas} bind:selection {store} viewId={view.id} />
        </SvelteFlowProvider>
      {/key}
      {#if view.nodes.length === 0}
        <p class="empty">
          Klicke links auf einen Baustein oder ziehe ihn hierher. Verbinde zwei Bausteine, indem du
          am Rand des einen beginnst und zum anderen ziehst.
        </p>
      {/if}
    </main>

    <aside class="inspector"><Inspector {store} {view} {selection} /></aside>
  {/if}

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

  h1 {
    max-width: 18rem;
    overflow: hidden;
    font-size: 1.125rem;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  nav {
    display: flex;
    flex: 1;
    gap: 0.25rem;
    margin-left: 1rem;
    overflow-x: auto;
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
      margin-left: 0;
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
