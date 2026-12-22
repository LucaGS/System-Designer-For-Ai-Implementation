<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type Summary } from './lib/api';
  import {
    LONG_RULE_LINES,
    MAX_RULE_LENGTH,
    hasPaths,
    importRules,
    lineCount,
    readMarkdown,
    removeRule,
    renameRule,
    updateRule,
    type MarkdownFile,
  } from './lib/rules';
  import type { DesignStore } from './lib/store.svelte';

  let { store, onclose }: { store: DesignStore; onclose: () => void } = $props();

  let dialog: HTMLDialogElement;
  let others = $state.raw<Summary[]>([]);
  let source = $state('');
  let dragging = $state(false);
  let done = $state('');
  let errors = $state.raw<string[]>([]);

  const rules = $derived(store.design.rules ?? []);

  function report(message = '', problems: string[] = []) {
    done = message;
    errors = problems;
  }

  function add(files: MarkdownFile[], problems: string[] = []) {
    const result = importRules(store.design, files);
    if (result.design !== store.design) store.change(result.design);
    const parts = [
      ['Hinzugefügt', result.added],
      ['Ersetzt', result.replaced],
      ['Unverändert', result.unchanged],
    ] as const;
    report(
      parts
        .filter(([, names]) => names.length > 0)
        .map(([title, names]) => `${title}: ${names.join(', ')}.`)
        .join(' '),
      [...problems, ...result.errors],
    );
  }

  async function addFiles(files: Iterable<File>) {
    const read = await Promise.allSettled([...files].map(readMarkdown));
    add(
      read.flatMap((item) => (item.status === 'fulfilled' ? [item.value] : [])),
      read.flatMap((item) => (item.status === 'rejected' ? [(item.reason as Error).message] : [])),
    );
  }

  async function copyFromDesign(event: SubmitEvent) {
    event.preventDefault();
    try {
      const { document } = await api.read(source);
      if (document.rules?.length) add(document.rules);
      else report('Dieser Entwurf hat keine Regeln.');
    } catch (reason) {
      report('', [(reason as Error).message]);
    }
  }

  function rename(id: string, input: HTMLInputElement) {
    const next = renameRule(store.design, id, input.value);
    if (next) {
      store.change(next);
      report();
    } else report('', [`„${input.value}“ geht nicht. Der Name ist leer oder schon vergeben.`]);
    // Shows the cleaned name, or the old one if the new one was refused.
    input.value = store.design.rules!.find((rule) => rule.id === id)!.file;
  }

  function remove(id: string, file: string) {
    if (!confirm(`„${file}“ aus diesem Entwurf entfernen?`)) return;
    store.change(removeRule(store.design, id));
    report(`Entfernt: ${file}.`);
  }

  function drop(event: DragEvent) {
    event.preventDefault();
    dragging = false;
    if (!store.readonly && event.dataTransfer?.files.length) void addFiles(event.dataTransfer.files);
  }

  onMount(async () => {
    dialog.showModal();
    if (store.readonly) return;
    try {
      others = (await api.list()).filter(({ id }) => id !== store.id);
    } catch {
      // Copying from another design is then not offered, everything else still works.
    }
  });
</script>

<dialog
  bind:this={dialog}
  class={{ dragging }}
  {onclose}
  aria-labelledby="rules-title"
  ondragover={(event) => {
    event.preventDefault();
    dragging = !store.readonly;
  }}
  ondragleave={(event) => {
    if (!dialog.contains(event.relatedTarget as Node | null)) dragging = false;
  }}
  ondrop={drop}
>
  <header>
    <h2 id="rules-title">Eigene Regeln</h2>
    <button class="button quiet" onclick={() => dialog.close()}>Schließen</button>
  </header>

  <p>
    Feste Vorgaben als .md-Dateien, zum Beispiel für Design oder Clean Code. Sie gehören zu diesem
    Entwurf. Wer ihn mit Konto öffnen darf, sieht sie, im öffentlichen Link fehlen sie.
  </p>

  {#if !store.readonly}
    <div class="sources">
      <label class="field">
        .md-Dateien auswählen oder hierher ziehen
        <input
          type="file"
          accept=".md,.markdown,text/markdown"
          multiple
          onchange={(event) => {
            const input = event.currentTarget;
            const files = [...(input.files ?? [])];
            // Otherwise choosing the same file again would not be noticed.
            input.value = '';
            void addFiles(files);
          }}
        />
      </label>
      {#if others.length > 0}
        <form onsubmit={copyFromDesign}>
          <label class="field">
            Regeln aus einem anderen Entwurf kopieren
            <select bind:value={source} required>
              <option value="" disabled>Entwurf wählen</option>
              {#each others as design (design.id)}
                <option value={design.id}>{design.name || 'Ohne Namen'}</option>
              {/each}
            </select>
          </label>
          <button class="button">Kopieren</button>
        </form>
      {/if}
    </div>
  {/if}

  <div role="status">{#if done}<p>{done}</p>{/if}</div>
  {#if errors.length > 0}
    <ul class="error" role="alert">
      {#each errors as error, index (index)}<li>{error}</li>{/each}
    </ul>
  {/if}

  {#each rules as rule (rule.id)}
    {const lines = $derived(lineCount(rule.content))}
    <details>
      <summary>
        <strong>{rule.file}</strong>
        <span class="note">
          {rule.id}, {lines} {lines === 1 ? 'Zeile' : 'Zeilen'}, {hasPaths(rule.content)
            ? 'gilt nur für bestimmte Dateien'
            : 'gilt immer'}
        </span>
      </summary>
      {#if lines > LONG_RULE_LINES}
        <p class="note">
          Über {LONG_RULE_LINES} Zeilen werden Regeln schlechter befolgt. Kürze sie, oder teile sie auf
          und beschränke die Teile mit „paths“ auf passende Dateien.
        </p>
      {/if}
      {#if !store.readonly}
        <div class="row">
          <label class="field">
            Dateiname
            <input
              value={rule.file}
              maxlength="100"
              spellcheck="false"
              onchange={(event) => rename(rule.id, event.currentTarget)}
            />
          </label>
          <button
            class="button"
            aria-label="{rule.file} entfernen"
            onclick={() => remove(rule.id, rule.file)}>Entfernen</button
          >
        </div>
      {/if}
      <label class="field">
        Inhalt
        <textarea
          value={rule.content}
          readonly={store.readonly}
          maxlength={MAX_RULE_LENGTH}
          spellcheck="false"
          oninput={(event) =>
            store.change(
              updateRule(store.design, rule.id, event.currentTarget.value),
              `rule-${rule.id}`,
            )}
        ></textarea>
      </label>
    </details>
  {:else}
    <p class="note">Noch keine Regeln.</p>
  {/each}
</dialog>

<style>
  dialog {
    width: min(44rem, calc(100% - 2rem));
    padding: 1.25rem;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: var(--sheet);
    color: inherit;
  }

  dialog[open] {
    display: grid;
    gap: 1rem;
  }

  dialog.dragging {
    outline: 3px dashed var(--mark);
    outline-offset: -6px;
  }

  dialog::backdrop {
    background: rgb(20 40 58 / 0.4);
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
  }

  h2 {
    font-size: 1.375rem;
  }

  .sources {
    display: grid;
    gap: 0.75rem;
  }

  form,
  .row {
    display: flex;
    align-items: end;
    gap: 0.75rem;
  }

  :is(form, .row) .field {
    flex: 1;
    min-width: 0;
  }

  [role='status']:empty {
    display: none;
  }

  ul {
    margin: 0;
    padding-left: 1.25rem;
  }

  [role='status'],
  ul,
  summary {
    overflow-wrap: anywhere;
  }

  details {
    padding-top: 0.75rem;
    border-top: 1px solid var(--line);
  }

  summary {
    cursor: pointer;
  }

  details[open] > :global(* + *) {
    margin-top: 0.75rem;
  }

  .note {
    font-size: 0.875rem;
    color: var(--ink-soft);
  }

  summary .note {
    margin-left: 0.5rem;
  }

  textarea {
    max-height: 50vh;
    font-family: ui-monospace, monospace;
  }
</style>
