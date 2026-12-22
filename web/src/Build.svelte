<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type BuildTask, type Criterion } from './lib/api';
  import Compare from './Compare.svelte';
  import type { BuildStore } from './lib/build.svelte';
  import { checkDesign } from './lib/check';
  import { releaseTasks } from './lib/export';
  import { addQuestion, updateQuestion } from './lib/model';
  import { isDone, proofOf } from './lib/progress';
  import type { DesignStore } from './lib/store.svelte';

  let { store, build: progress, onopen }: { store: DesignStore; build: BuildStore; onopen: (id: string) => void } = $props();

  let error = $state('');
  let working = $state(false);
  let command = $state('');
  let secret = $state('');
  let copied = $state('');
  /** What the user opened or closed, which an update must not change. */
  let opened = $state<Record<string, boolean>>({});
  let answers = $state<Record<string, string>>({});

  const build = $derived(progress.state);
  const design = $derived(store.design);
  const blocked = $derived(checkDesign(design).some(({ severity }) => severity === 'error'));
  const current = $derived(new Map(blocked ? [] : releaseTasks(design).map((task) => [task.id, task.fingerprint])));
  const released = $derived(build?.released);
  const tasks = $derived(build?.tasks ?? []);
  // The save state is read so that this follows every save.
  const changed = $derived(released && (store.saveState !== 'saved' || store.version !== released.version));
  const affected = $derived(
    blocked
      ? 0
      : tasks.filter(({ id, fingerprint }) => current.get(id) !== fingerprint).length +
          [...current.keys()].filter((id) => !tasks.some((task) => task.id === id)).length,
  );
  const done = $derived(tasks.filter(isDone).length);
  const failing = $derived(tasks.filter((task) => task.criteria.some((criterion) => proofOf(criterion) === 'failed')).length);

  type Look = 'plain' | 'call' | 'done' | 'failed';
  function describe(task: BuildTask): [string, Look] {
    const proofs = task.criteria.map(proofOf);
    if (isDone(task) && proofs.includes('failed')) return ['Tests schlagen fehl', 'failed'];
    const tested = proofs.length > 0 && proofs.every((proof) => proof === 'passed');
    if (task.status === 'reported' && tested) return ['Gemeldet, alle Tests grün. Wartet auf deine Abnahme', 'call'];
    if (task.status === 'accepted' && tested) return ['Abgenommen, alle Tests grün', 'done'];
    if (task.status === 'accepted') return ['Abgenommen', 'done'];
    if (task.status === 'reported') return ['Gemeldet, wartet auf deine Abnahme', 'call'];
    if (task.questions.some(({ answer }) => answer === null)) return ['Wartet auf deine Antwort', 'call'];
    if (task.status === 'working') return ['In Arbeit', 'plain'];
    if (task.waitsFor.length > 0) return [`Kommt nach ${task.waitsFor.join(', ')}`, 'plain'];
    return ['Bereit', 'plain'];
  }

  /** Whether the design has changed since Claude Code did the task. */
  const outdated = (task: BuildTask) =>
    isDone(task) && current.has(task.id) && current.get(task.id) !== task.builtFingerprint;

  const time = (value: string) => new Date(value).toLocaleString('de', { dateStyle: 'medium', timeStyle: 'short' });

  async function attempt(action: () => Promise<unknown>) {
    error = '';
    working = true;
    try {
      await action();
      await progress.refresh();
    } catch (reason) {
      error = (reason as Error).message;
    }
    working = false;
  }

  const release = () =>
    attempt(async () => {
      await store.flush();
      if (store.saveState !== 'saved') throw new Error(store.saveError || 'Der Entwurf ist noch nicht gespeichert.');
      await api.release(store.id, store.version);
    });

  function answer(event: SubmitEvent, id: string, question: string) {
    event.preventDefault();
    const text = answers[id]?.trim();
    if (!text) return;
    void attempt(async () => {
      await api.answer(store.id, id, text);
      // The answer also belongs to the design, or the next one to read it would ask again.
      const [next, key] = addQuestion(store.design, question);
      store.change(updateQuestion(next, key, { answer: text }));
    });
  }

  const createKey = () =>
    attempt(async () => {
      const name = `Umsetzung ${design.project.name}`.slice(0, 40).trim();
      const { token } = await api.createToken(name, store.id, 'build');
      command = `claude mcp add --transport http aufgaben ${location.origin}/mcp/build --header "Authorization: Bearer ${token}"`;
    });

  async function copy(text: string) {
    await navigator.clipboard.writeText(text).then(
      () => (copied = text),
      () => (copied = ''),
    );
  }

  const createTestKey = () =>
    attempt(async () => {
      const name = `Tests ${design.project.name}`.slice(0, 40).trim();
      const { token } = await api.createToken(name, store.id, 'test');
      secret = `gh secret set SYSTEM_DESIGNER_KEY --body "${token}"`;
    });

  const setup = `Richte GitHub Actions so ein, dass bei jedem Push alle Tests laufen, und melde die Ergebnisse an den System Designer.

1. Lass die Tests einen Bericht im Format JUnit-XML schreiben. Bei mehreren Testläufen entsteht für jeden eine Datei.
2. Füge im selben Job nach den Tests diesen Schritt ein. Passe nur die Pfade der Berichte an und wiederhole die Zeile mit \`--form\` für jede Datei.
3. Der Name jedes Tests muss die ID des Kriteriums enthalten, das er prüft, zum Beispiel \`AC-1.1\` oder \`ac_1_1\`. Ergänze sie, wo sie fehlt.

Überspringe oder lösche dafür keinen Test. Das Secret SYSTEM_DESIGNER_KEY lege ich selbst an.

\`\`\`yaml
- name: Ergebnisse an den System Designer melden
  if: \${{ !cancelled() && github.event_name == 'push' }}
  env:
    KEY: \${{ secrets.SYSTEM_DESIGNER_KEY }}
  run: |
    curl --fail-with-body --retry 3 "${location.origin}/api/test-report" \\
      --header "Authorization: Bearer $KEY" \\
      --form "report=@junit.xml" \\
      --form-string "commit=$GITHUB_SHA" \\
      --form-string "branch=$GITHUB_REF_NAME" \\
      --form-string "repository=$GITHUB_REPOSITORY" \\
      --form-string "run=$GITHUB_RUN_ID"
\`\`\``;

  const PROOFS = {
    passed: 'Test bestanden',
    failed: 'Test fehlgeschlagen',
    skipped: 'Test übersprungen, das beweist nichts',
    missing: 'Kein Test nennt dieses Kriterium',
  };
  const namesOf = ({ tests }: Criterion) =>
    tests ? (tests.failed.length > 0 ? tests.failed : tests.passed.length > 0 ? tests.passed : tests.skipped).join('\n') : '';

  onMount(() => attempt(async () => {}));
</script>

<div class="build">
  <section>
    <h1>Umsetzung mit Claude Code</h1>
    {#if build && !released}
      <p>
        Gib den Entwurf frei, dann kann Claude Code die Aufgaben direkt von hier holen. Es bekommt immer nur den Stand, den
        du freigegeben hast.
      </p>
    {:else if released}
      <p>
        {done} von {tasks.length} Aufgaben umgesetzt. Freigegeben am {time(released.at)} von {released.by}.
      </p>
      {#if build?.tests}
        <p class={{ failed: failing > 0 }}>
          {failing === 0
            ? 'Kein Test zu einem Kriterium schlägt fehl.'
            : failing === 1
              ? 'Bei einer Aufgabe schlagen Tests fehl.'
              : `Bei ${failing} Aufgaben schlagen Tests fehl.`}
          Letzter Testlauf am {time(build.tests.at)}{build.tests.branch ? ` auf ${build.tests.branch}` : ''}{build.tests.commit
            ? `, Commit ${build.tests.commit.slice(0, 7)}`
            : ''}.
          {#if build.tests.url}<a href={build.tests.url} target="_blank" rel="noreferrer">Auf GitHub ansehen</a>{/if}
        </p>
      {/if}
    {/if}
    {#if blocked}
      <p>
        Vor der Freigabe fehlt noch etwas.
        <button class="link" onclick={() => onopen('EXPORT')}>Ansehen, was fehlt</button>
      </p>
    {:else if build && !store.readonly && (!released || changed || !released.own)}
      {#if released && !released.own}
        <p>Dein Claude Code arbeitet nur mit einem Stand, den du selbst freigegeben hast.</p>
      {:else if released}
        <p>
          Der Entwurf wurde seit der Freigabe geändert.
          {affected === 0
            ? 'Keine Aufgabe ist davon betroffen.'
            : affected === 1
              ? 'Eine Aufgabe ist davon betroffen.'
              : `${affected} Aufgaben sind davon betroffen.`}
        </p>
      {/if}
      <button class={['button', { primary: !released || affected > 0 }]} disabled={working} onclick={release}>
        {released ? 'Neuen Stand freigeben' : 'Stand freigeben'}
      </button>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </section>

  {#if released && !store.readonly}
    <details bind:open={() => opened.connect ?? tasks.every(({ status }) => status === 'open'), (open) => (opened.connect = open)}>
      <summary>Claude Code verbinden</summary>
      <ol>
        <li>
          Führe diesen Befehl einmal im Ordner deines Projekts aus.
          {#if command}
            <code class="command">{command}</code>
            <button class="button" onclick={() => copy(command)}>{copied === command ? 'Kopiert' : 'Befehl kopieren'}</button>
            <p class="note">
              Der Schlüssel darin wird nur jetzt angezeigt. Er reicht nur für die Aufgaben dieses Entwurfs, du löschst ihn
              unter „Mein Konto“.
            </p>
          {:else}
            <button class="button" disabled={working} onclick={createKey}>Befehl mit Schlüssel erstellen</button>
          {/if}
        </li>
        <li>Starte Claude Code und schreibe: <code>Setze die nächste Aufgabe um.</code></li>
      </ol>
    </details>
    <details>
      <summary>Tests aus GitHub verbinden</summary>
      <p class="note">
        Dann zeigen die Tests, ob die Kriterien erfüllt sind, und nicht nur die Aussage von Claude Code. Dein Projekt muss
        dafür auf GitHub liegen.
      </p>
      <ol>
        <li>
          Lege den Schlüssel in GitHub ab. Führe den Befehl selbst im Ordner deines Projekts aus, damit Claude Code ihn nicht
          kennt.
          {#if secret}
            <code class="command">{secret}</code>
            <button class="button" onclick={() => copy(secret)}>{copied === secret ? 'Kopiert' : 'Befehl kopieren'}</button>
            <p class="note">Der Schlüssel wird nur jetzt angezeigt. Er kann nur Testergebnisse für diesen Entwurf melden.</p>
          {:else}
            <button class="button" disabled={working} onclick={createTestKey}>Befehl mit Schlüssel erstellen</button>
          {/if}
        </li>
        <li>
          Gib Claude Code diesen Auftrag.
          <button class="button" onclick={() => copy(setup)}>{copied === setup ? 'Kopiert' : 'Auftrag kopieren'}</button>
          <details class="preview">
            <summary>Auftrag ansehen</summary>
            <pre>{setup}</pre>
          </details>
        </li>
      </ol>
    </details>
  {/if}

  {#if build && !store.readonly}
    <Compare {store} {tasks} {onopen} suggested={build.tests?.url?.split('/actions/')[0]} />
  {/if}

  {#if tasks.length > 0}
    <ol class="tasks">
      {#each tasks as task (task.id)}
        <li>
          <h2>
            <button class="link" onclick={() => onopen(task.id)}>{task.title}</button>
            <small>{task.id}</small>
          </h2>
          <p class={['status', describe(task)[1]]}>{describe(task)[0]}</p>
          {#if outdated(task)}
            <p>Der Entwurf hat sich seitdem geändert. Gib ihn neu frei und lass die Aufgabe noch einmal umsetzen.</p>
          {/if}
          {#each task.questions as { id, question, answer: given } (id)}
            <div class="question">
              <p>{question}</p>
              {#if given !== null}
                <p><strong>{given}</strong></p>
              {:else if !store.readonly}
                <form onsubmit={(event) => answer(event, id, question)}>
                  <label class="field">Deine Antwort <textarea rows="2" required bind:value={answers[id]}></textarea></label>
                  <button class="button primary" disabled={working}>Antworten</button>
                </form>
              {/if}
            </div>
          {/each}
          {#if task.summary && task.status !== 'working'}
            <p class="text">{task.summary}</p>
          {/if}
          {#if build?.tests || (task.summary && task.status !== 'working')}
            <details
              bind:open={() => opened[task.id] ?? task.criteria.some((criterion) => proofOf(criterion) === 'failed'),
              (open) => (opened[task.id] = open)}
            >
              <summary>Nachweise{task.commit ? ` zu Commit ${task.commit.slice(0, 7)}` : ''}</summary>
              {#if !build?.tests}
                <p class="note">So hat Claude Code sie gemeldet. Unabhängig geprüft sind sie nicht.</p>
              {/if}
              <dl>
                {#each task.criteria as criterion (criterion.id)}
                  <dt>{criterion.id} {criterion.text}</dt>
                  {#if build?.tests}
                    <dd class={['proof', proofOf(criterion)]} title={namesOf(criterion)}>
                      {PROOFS[proofOf(criterion)]}{proofOf(criterion) === 'failed' ? `: ${criterion.tests?.failed.join(', ')}` : ''}
                    </dd>
                  {/if}
                  {#if task.status !== 'working' && (criterion.evidence || !build?.tests)}
                    <dd class="text">
                      {build?.tests ? 'Claude Code: ' : ''}{criterion.evidence ?? 'Kein Nachweis'}
                    </dd>
                  {/if}
                {/each}
              </dl>
            </details>
          {/if}
          {#if !store.readonly && task.status !== 'open'}
            <div class="actions">
              {#if task.status === 'reported'}
                <button
                  class="button primary"
                  disabled={working}
                  onclick={() => attempt(() => api.setTaskStatus(store.id, task.id, 'accepted'))}>Abnehmen</button
                >
              {/if}
              <button
                class="button"
                disabled={working}
                onclick={() => attempt(() => api.setTaskStatus(store.id, task.id, 'open'))}
                >{task.status === 'working' ? 'Zurücksetzen' : 'Noch einmal umsetzen'}</button
              >
            </div>
          {/if}
        </li>
      {/each}
    </ol>
  {/if}
</div>

<style>
  .build {
    display: grid;
    align-content: start;
    gap: 1.5rem;
    height: 100%;
    padding: 1.5rem;
    overflow-y: auto;
    background: var(--sheet);
  }

  .build > * {
    max-width: 48rem;
  }

  section,
  .question,
  .question form,
  li {
    display: grid;
    justify-items: start;
    gap: 0.6rem;
    min-width: 0;
  }

  h1 {
    font-size: 1.5rem;
    line-height: 1.25;
  }

  h2 {
    font-size: 1.125rem;
  }

  h2 small {
    margin-left: 0.4rem;
    font-weight: 400;
    color: var(--ink-soft);
  }

  ol {
    display: grid;
    gap: 1rem;
    margin: 0;
    padding-left: 1.25rem;
  }

  summary {
    cursor: pointer;
  }

  details > ol {
    padding-top: 0.75rem;
  }

  details > ol > li {
    display: list-item;
  }

  details > ol .button,
  details > ol .command {
    display: block;
    margin-top: 0.5rem;
  }

  .tasks {
    gap: 0;
    padding: 0;
    list-style: none;
  }

  .tasks > li {
    padding: 1rem 0;
    border-top: 1px solid var(--line);
  }

  .status {
    color: var(--ink-soft);
  }

  .status.call {
    color: var(--mark);
    font-weight: 600;
  }

  .failed,
  .status.failed {
    font-weight: 600;
    color: var(--bad);
  }

  .proof.passed {
    color: var(--good);
  }

  .proof.passed::before {
    content: '✓ ';
  }

  .proof.failed::before,
  .status.failed::before {
    content: '✗ ';
  }

  .preview {
    margin-top: 0.5rem;
  }

  pre {
    margin: 0.5rem 0 0;
    padding: 0.75rem;
    border-radius: 6px;
    background: var(--paper);
    font-size: 0.8125rem;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .status.done::before {
    content: '✓ ';
  }

  .question {
    width: 100%;
    padding: 0.75rem 1rem;
    border-radius: 8px;
    background: var(--paper);
  }

  .question form,
  .question .field {
    width: 100%;
  }

  .question p,
  .text {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  code {
    font-size: 0.875rem;
    overflow-wrap: anywhere;
  }

  .command {
    padding: 0.5rem 0.75rem;
    border-radius: 6px;
    background: var(--paper);
  }

  .note {
    margin-top: 0.5rem;
    font-size: 0.875rem;
    color: var(--ink-soft);
  }

  dl {
    margin: 0.5rem 0 0;
  }

  dd + dt {
    margin-top: 0.75rem;
  }

  dt {
    font-weight: 600;
  }

  dd {
    margin: 0 0 0.4rem;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }

  .link {
    padding: 0;
    border: 0;
    background: none;
    font: inherit;
    text-align: left;
    text-decoration: underline;
    cursor: pointer;
  }
</style>
