<script lang="ts">
  import { SvelteFlowProvider } from '@xyflow/svelte';
  import { onDestroy, onMount, setContext, tick } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import type { StoredDesign } from './lib/api';
  import { Assistant } from './lib/assist.svelte';
  import { BuildStore } from './lib/build.svelte';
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
  import { marksOf } from './lib/progress';
  import { search } from './lib/search';
  import { DesignStore, type SaveState } from './lib/store.svelte';
  import AssistPanel from './AssistPanel.svelte';
  import Build from './Build.svelte';
  import Canvas from './Canvas.svelte';
  import Detail from './Detail.svelte';
  import Export from './Export.svelte';
  import Inspector from './Inspector.svelte';
  import KindIcon from './KindIcon.svelte';
  import Login from './Login.svelte';
  import Plan from './Plan.svelte';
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

  const SECTIONS = { DIAGRAM: 'Diagramm', PLAN: 'Plan', EXPORT: 'Export', BUILD: 'Umsetzung' } as const;
  type Section = keyof typeof SECTIONS;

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
  const assistant = new Assistant(store);
  const build = new BuildStore(store.id);
  const marks = $derived(marksOf(store.design, build.state?.tasks ?? []));
  setContext('marks', () => marks);
  let asking = $state(false);
  let sharing = $state(false);
  let showingRules = $state(false);
  let canvas = $state<Canvas>();
  let selection = $state.raw<string[]>([]);
  let query = $state('');

  const design = $derived(store.design);
  const found = $derived(search(design, query));
  const fromAddress = () => location.hash.split('/')[1] ?? '';
  // An empty software starts with the question who uses it, everything else with its parts.
  // svelte-ignore state_referenced_locally
  const start = design.elements.some((element) => !['actor', 'external'].includes(element.kind))
    ? SYSTEM
    : CONTEXT;
  let chosen = $state.raw([start, fromAddress()]);
  const sectionOf = (address: string): Section =>
    address === 'PLAN' || address === 'EXPORT' || (address === 'BUILD' && onclose) ? address : 'DIAGRAM';
  let section = $state(sectionOf(fromAddress()));
  // Only people with an account can follow the implementation.
  const sections = $derived(Object.entries(SECTIONS).filter(([id]) => id !== 'BUILD' || onclose));
  const planParts = $derived([
    { id: 'requirements', name: 'Anforderungen', count: design.requirements.length },
    { id: 'decisions', name: 'Entscheidungen', count: design.decisions.length },
    { id: 'questions', name: 'Fragen', count: design.questions.length },
    { id: 'tasks', name: 'Aufgaben', count: design.tasks.length },
    { id: 'commands', name: 'Befehle', count: design.project.commands?.length ?? 0 },
  ]);

  // The chosen place can disappear, for example by deleting it. Then the nearest one around it opens.
  const place = $derived(chosen.findLast((candidate) => placeExists(design, candidate)) ?? CONTEXT);
  const narrow = new MediaQuery('max-width: 60rem');
  /** Next to the diagram the properties take turns with the AI. Elsewhere it is always there, if there is room. */
  const showsAssistant = $derived(!store.readonly && (asking || (section !== 'DIAGRAM' && !narrow.current)));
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
    section = 'DIAGRAM';
    chosen = [start, ...pathTo(design, id), id];
    selection = [];
    if (fromAddress() !== id) history.pushState(null, '', `#${store.id}/${id}`);
  }

  function followAddress() {
    const id = fromAddress();
    section = sectionOf(id);
    if (section !== 'DIAGRAM') return;
    chosen = [start, ...(placeExists(design, id) ? pathTo(design, id) : []), id];
    selection = [];
  }

  function openSection(next: Section) {
    if (next === 'DIAGRAM') return go(place);
    section = next;
    if (fromAddress() !== next) history.pushState(null, '', `#${store.id}/${next}`);
  }

  const scrollTo = (id: string) => document.getElementById(id)?.scrollIntoView({ block: 'start' });

  /** Leads to where something can be changed. */
  async function reveal(id: string) {
    if (id === 'EXPORT') return openSection(id);
    const { elements, fields } = indexOf(design);
    const field = fields.get(id);
    const relation = design.relations.find((item) => item.id === id);
    if (/^(REQ|AC|DEC|Q|TASK)-|^tasks$/.test(id)) {
      openSection('PLAN');
      await tick();
      scrollTo(id);
    } else if (field) go(field.owner.id);
    else if (elements.has(id)) {
      const around = pathTo(design, id).at(-2) ?? SYSTEM;
      const { kind } = elements.get(id)!;
      go(kind === 'actor' || kind === 'external' ? CONTEXT : around);
      if (elements.get(id)!.parent || !['entity', 'module'].includes(kind)) {
        await tick();
        canvas?.focus(id);
      } else go(id);
    } else if (relation) go(relation.from === SYSTEM ? CONTEXT : SYSTEM);
    else if (id === 'project') go(SYSTEM);
    else go(id);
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

  // Visitors with a public link have no account with which to look for changes.
  onMount(() => {
    if (!onclose) return;
    const stops = [store.watch(), build.watch()];
    return () => stops.forEach((stop) => stop());
  });

  onDestroy(() => {
    assistant.stop();
    void store.flush().finally(() => store.dispose());
  });
</script>

<svelte:window onkeydown={handleKey} onbeforeunload={warnAboutUnsaved} onpopstate={followAddress} />
<svelte:head><title>{design.project.name || 'Ohne Namen'} | System Designer</title></svelte:head>

<div class={['editor', { plain: section === 'EXPORT' || section === 'BUILD', bare: store.readonly && section !== 'DIAGRAM', closed: section !== 'DIAGRAM' && !showsAssistant }]}>
  <header>
    {#if onclose}
      <button class="button quiet" onclick={close}>Alle Entwürfe</button>
    {/if}
    <nav class="sections" aria-label="Bereiche">
      {#each sections as [id, name] (id)}
        <button
          class="view"
          aria-current={id === section ? 'page' : undefined}
          onclick={() => openSection(id as Section)}>{name}</button
        >
      {/each}
    </nav>
    {#if section === 'DIAGRAM'}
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
    {:else}
      <span class="gap"></span>
    {/if}
    {#if store.readonly}
      <span class="save">Nur lesen</span>
    {:else}
      <span
        class={['save', { error: store.saveState !== 'saved' && store.saveError }]}
        role="status"
      >
        {SAVE_TEXTS[store.saveState]}
      </span>
      <button class="button" aria-label="Rückgängig" title="Rückgängig" onclick={() => store.undo()} disabled={!store.canUndo}>
        <svg class="arrow" viewBox="0 0 16 16" aria-hidden="true"><path d="M6 3 2.5 6.5 6 10M3 6.5h6.5a3.5 3.5 0 0 1 0 7H7" /></svg>
      </button>
      <button class="button" aria-label="Wiederholen" title="Wiederholen" onclick={() => store.redo()} disabled={!store.canRedo}>
        <svg class="arrow" viewBox="0 0 16 16" aria-hidden="true"><path d="m10 3 3.5 3.5L10 10m3-3.5H6.5a3.5 3.5 0 0 0 0 7H9" /></svg>
      </button>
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
    <input
      class="cell"
      type="search"
      placeholder="Suchen"
      aria-label="Im Entwurf suchen"
      bind:value={query}
      onkeydown={(event) => {
        if (event.key === 'Enter' && found.hits[0]) void reveal(found.hits[0].id);
        else if (event.key === 'Escape') query = '';
      }}
    />
    {#if query.trim()}
      {#each found.hits as { id, name, note } (id)}
        <button class="kind hit" onclick={() => reveal(id)}>{name || 'Ohne Namen'}<span>{note}</span></button>
      {:else}
        <p class="more">Nichts gefunden.</p>
      {/each}
      {#if found.more > 0}<p class="more">{found.more} weitere. Gib mehr ein, um sie einzugrenzen.</p>{/if}
    {:else if section === 'PLAN'}
      {#each planParts as part (part.id)}
        <button class="kind part" onclick={() => scrollTo(part.id)}>{part.name}<span>{part.count}</span></button>
      {/each}
    {:else if section === 'DIAGRAM'}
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
    {/if}
  </aside>

  <main>
    {#if section === 'PLAN'}
      <Plan {store} />
    {:else if section === 'EXPORT'}
      <Export {design} onopen={reveal} />
    {:else if section === 'BUILD'}
      <Build {store} {build} onopen={reveal} />
    {:else if detail}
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
      {:else if place === CONTEXT && design.elements.length === 0 && !store.readonly}
        <p class="empty start">
          Beschreibe unter „KI“, was du bauen willst. Oder zeichne selbst: Ein Doppelklick auf
          die Software öffnet ihr Inneres.
        </p>
      {/if}
    {/if}
  </main>

  <aside class="inspector">
    {#if !store.readonly}
      <div class="tabs">
        {#if section === 'DIAGRAM'}
          <button class="view" aria-pressed={!asking} onclick={() => (asking = false)}>Eigenschaften</button>
        {/if}
        <button class="view" aria-pressed={showsAssistant} onclick={() => (asking = section === 'DIAGRAM' || !asking)}>
          KI{assistant.busy ? ' arbeitet' : assistant.open ? ' (Vorschlag)' : ''}
        </button>
      </div>
    {/if}
    {#if showsAssistant}
      <div class="assistant">
        <AssistPanel
          {assistant}
          place={section === 'DIAGRAM' ? (selection[0] ?? place) : section}
          empty={design.elements.length === 0}
          onaccept={() => canvas?.fit()}
        />
      </div>
    {:else if section === 'DIAGRAM'}
      <Inspector {store} {view} {place} selection={inspected} onopen={go} />
    {/if}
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

  /* The export needs no list on the left, and readers have nothing to ask on the right. */
  .plain .palette,
  .bare .inspector {
    display: none;
  }

  .plain main {
    grid-column-start: palette;
  }

  .bare main {
    grid-column-end: inspector;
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

  .gap {
    flex: 1;
  }

  .path {
    padding-left: 0.5rem;
    border-left: 1px solid var(--line);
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
  .view[aria-pressed='true'],
  .view[aria-current] {
    color: var(--ink);
  }

  .view[aria-pressed='true'],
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

  .arrow {
    display: block;
    width: 1rem;
    height: 1.5em;
    fill: none;
    stroke: currentcolor;
    stroke-width: 1.5;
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

  .part {
    justify-content: space-between;
    cursor: pointer;
  }

  .part span {
    color: var(--ink-soft);
  }

  .palette input {
    flex: none;
    width: calc(100% - 1rem);
    margin: 0 0.5rem 0.75rem;
  }

  .hit {
    display: grid;
    gap: 0;
    cursor: pointer;
  }

  .hit span,
  .more {
    font-size: 0.875rem;
    color: var(--ink-soft);
  }

  .more {
    padding: 0.45rem 0.5rem;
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

  .start {
    top: 1.5rem;
  }

  .inspector {
    grid-area: inspector;
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
    border-left: 1px solid var(--line);
  }

  .tabs {
    display: flex;
    flex: none;
    margin: -0.5rem 0 0 -0.6rem;
  }

  .assistant {
    flex: 1;
    min-height: 0;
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

    .closed {
      grid-template-rows: auto auto auto minmax(0, 1fr) auto;
    }

    .closed .inspector {
      padding-bottom: 0;
    }

    .palette {
      flex-direction: row;
      align-items: center;
      overflow: auto hidden;
      padding-block: 0.25rem;
      border-right: 0;
      border-bottom: 1px solid var(--line);
    }

    .palette input {
      width: 7rem;
      margin: 0 0.25rem;
    }

    .hit {
      max-width: 14rem;
    }

    .more {
      flex: none;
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
      order: 1;
    }

    .sections {
      flex-basis: 100%;
    }

    .path,
    .views {
      padding-left: 0;
      border-left: 0;
    }

    .save {
      margin-left: auto;
    }

    .tabs {
      position: sticky;
      top: 0;
      z-index: 1;
      margin: 0 -1rem;
      padding: 0.4rem 0.4rem 0;
      background: var(--sheet);
    }

    .inspector {
      border-top: 1px solid var(--line);
      border-left: 0;
      padding-top: 0;
      scroll-padding-top: 3rem;
    }
  }
</style>
