<script lang="ts">
  import { strToU8, zipSync } from 'fflate';
  import { checkDesign } from './lib/check';
  import { exportFiles, slug } from './lib/export';
  import type { Design } from './lib/model';

  let { design, onopen }: { design: Design; onopen: (id: string) => void } = $props();

  const findings = $derived(checkDesign(design));
  const errors = $derived(findings.filter(({ severity }) => severity === 'error'));
  const warnings = $derived(findings.filter(({ severity }) => severity === 'warning'));
  const files = $derived(errors.length === 0 ? exportFiles(design) : []);
  const firstPrompt = $derived(files.find(({ task }) => task)?.path);

  let chosen = $state('');
  let copied = $state('');
  const file = $derived(files.find(({ path }) => path === chosen) ?? files[0]);

  function download() {
    const folder = slug(design.project.name) || 'entwurf';
    // A fixed date, so that the same design always gives the same file.
    const options = { mtime: new Date(2000, 0, 1) };
    const archive = zipSync(Object.fromEntries(files.map(({ path, content }) => [path, strToU8(content)])), options);
    const url = URL.createObjectURL(new Blob([archive], { type: 'application/zip' }));
    const link = document.createElement('a');
    link.href = url;
    link.download = `${folder}.zip`;
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }

  async function copy(text: string, what: string) {
    try {
      await navigator.clipboard.writeText(text);
      copied = what;
    } catch {
      copied = '';
    }
  }
</script>

{#snippet list(items: typeof findings)}
  <ul>
    {#each items as { id, text }, index (index)}
      <li><button class="link" onclick={() => onopen(id)}>{text}</button></li>
    {/each}
  </ul>
{/snippet}

<div class="export">
  <section>
    <h1>Export für Claude Code</h1>
    {#if errors.length > 0}
      <h2>
        {errors.length === 1 ? 'Ein Punkt fehlt' : `${errors.length} Punkte fehlen`} noch, bevor daraus Prompts werden
      </h2>
      {@render list(errors)}
    {:else}
      <ol>
        <li>
          Lade die Dateien herunter und entpacke sie
          {design.project.repository ? 'im bestehenden Repository' : 'in einem leeren Repository'}.
        </li>
        <li>Starte für jede Datei in <code>prompts/</code> eine neue Sitzung in Claude Code, der Reihe nach:</li>
      </ol>
      <p class="command"><code>Setze @{firstPrompt} um.</code></p>
      <p class="note">Prüfe und committe nach jeder Aufgabe, bevor du die nächste beginnst.</p>
      <button class="button primary" onclick={download}>ZIP mit {files.length} Dateien herunterladen</button>
    {/if}
    {#if warnings.length > 0}
      <h2>Hinweise, die den Export nicht aufhalten</h2>
      {@render list(warnings)}
    {/if}
  </section>

  {#if file}
    <section class="files">
      <nav aria-label="Dateien">
        {#each files as { path } (path)}
          <button aria-current={path === file.path ? 'true' : undefined} onclick={() => (chosen = path)}>{path}</button>
        {/each}
      </nav>
      <div class="content">
        <button class="button" onclick={() => copy(file.content, file.path)}
          >{copied === file.path ? 'Kopiert' : 'Text kopieren'}</button
        >
        <pre>{file.content}</pre>
      </div>
    </section>
  {/if}
</div>

<style>
  .export {
    display: grid;
    align-content: start;
    gap: 2rem;
    height: 100%;
    padding: 1.5rem;
    overflow-y: auto;
    background: var(--sheet);
  }

  section,
  .content {
    display: grid;
    justify-items: start;
    gap: 0.75rem;
    min-width: 0;
  }

  h1 {
    font-size: 1.5rem;
    line-height: 1.25;
  }

  h2 {
    font-size: 1.125rem;
  }

  ul,
  ol {
    display: grid;
    gap: 0.35rem;
    max-width: 44rem;
    margin: 0;
    padding-left: 1.25rem;
  }

  code,
  pre {
    font-family: ui-monospace, 'Cascadia Code', Menlo, Consolas, monospace;
    font-size: 0.875rem;
  }

  .command {
    padding: 0.5rem 0.75rem;
    border-radius: 6px;
    background: var(--paper);
    overflow-wrap: anywhere;
  }

  .note {
    font-size: 0.875rem;
    color: var(--ink-soft);
  }

  .link {
    padding: 0;
    border: 0;
    background: none;
    text-align: left;
    text-decoration: underline;
    cursor: pointer;
  }

  .files {
    grid-template-columns: minmax(12rem, 18rem) minmax(0, 1fr);
    align-items: start;
    gap: 1.5rem;
    padding-top: 1.5rem;
    border-top: 1px solid var(--line);
  }

  nav {
    display: grid;
    width: 100%;
  }

  nav button {
    padding: 0.4rem 0.6rem;
    border: 0;
    border-left: 2px solid transparent;
    background: none;
    color: var(--ink-soft);
    text-align: left;
    overflow-wrap: anywhere;
    cursor: pointer;
  }

  nav button:hover {
    color: var(--ink);
  }

  nav button[aria-current] {
    border-color: var(--mark);
    color: var(--ink);
    font-weight: 600;
  }

  .content,
  pre {
    width: 100%;
  }

  pre {
    margin: 0;
    max-width: 52rem;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  @media (max-width: 50rem) {
    .files {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
