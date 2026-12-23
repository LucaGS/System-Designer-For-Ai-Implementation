<script lang="ts">
  import { api, type BuildTask, type Run } from './lib/api';
  import { hasNext } from './lib/progress';

  let {
    id,
    tasks,
    suggested = '',
  }: {
    id: string;
    tasks: BuildTask[];
    /** The repository of the design, as far as it is known. */
    suggested?: string;
  } = $props();

  const POLL_MS = 15_000;
  // The editor creates this anew for every design.
  // svelte-ignore state_referenced_locally
  const memory = `repository:${id}`;

  let entered = $state(localStorage.getItem(memory) ?? undefined);
  let run = $state.raw<Run | null>(null);
  let working = $state(false);
  let error = $state('');
  /** The repository to look at. Not what is being typed. */
  // svelte-ignore state_referenced_locally
  let watched = $state(entered ?? suggested);

  const repository = $derived(entered ?? suggested);
  const running = $derived(run !== null && run.status !== 'completed');

  async function look(address: string) {
    const latest = await api.latestRun(id, address);
    // GitHub lists a new run only after a moment.
    if (address === watched && latest && (!run || latest.id >= run.id)) run = latest;
  }

  $effect(() => {
    const address = watched;
    if (!address) return;
    look(address).catch((reason) => (error = (reason as Error).message));
    const timer = setInterval(() => {
      if (running && !document.hidden) look(address).catch(() => {});
    }, POLL_MS);
    return () => clearInterval(timer);
  });

  async function start(event: SubmitEvent) {
    event.preventDefault();
    error = '';
    working = true;
    try {
      const address = repository;
      const started = await api.startRun(id, address);
      localStorage.setItem(memory, address);
      watched = address;
      run = started;
    } catch (reason) {
      error = (reason as Error).message;
    }
    working = false;
  }
</script>

<section>
  <h2>Nächste Aufgabe auf GitHub umsetzen</h2>
  <form onsubmit={start}>
    <label class="field">
      Repository auf GitHub
      <input
        type="url"
        required
        placeholder="https://github.com/besitzer/name"
        value={repository}
        oninput={(event) => (entered = event.currentTarget.value)}
      />
    </label>
    <button class="button primary" disabled={working || running || !hasNext(tasks)}>
      {working ? 'Wird gestartet' : 'Claude starten'}
    </button>
  </form>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if run}
    <p role="status">
      {#if running}
        Claude arbeitet gerade.
      {:else if run.conclusion === 'success'}
        Der letzte Lauf ist fertig. Prüfe und merge seinen Pull Request oder beantworte die Rückfrage, bevor du neu startest.
      {:else if run.conclusion === 'cancelled'}
        Der letzte Lauf wurde abgebrochen.
      {:else}
        Der letzte Lauf ist fehlgeschlagen. Vielleicht ist noch ein Pull Request offen.
      {/if}
      <a href={run.url} target="_blank" rel="noreferrer">Auf GitHub ansehen</a>
    </p>
  {/if}
  {#if !hasNext(tasks) && !running}
    <p class="note">Gerade ist keine Aufgabe bereit.</p>
  {/if}
</section>

<style>
  section {
    max-width: 48rem;
    display: grid;
    gap: 0.6rem;
    min-width: 0;
  }

  h2 {
    font-size: 1.125rem;
  }

  form {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: 0.75rem;
  }

  .field {
    flex: 1 1 18rem;
    min-width: 0;
  }

  .note {
    font-size: 0.875rem;
    color: var(--ink-soft);
  }
</style>
