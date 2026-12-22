<script lang="ts">
  import { tick } from 'svelte';
  import {
    addCriterion,
    addDecision,
    addQuestion,
    addRequirement,
    addTask,
    removeItems,
    updateCriterion,
    updateDecision,
    updateProject,
    updateQuestion,
    updateRequirement,
    updateTask,
    type Decision,
    type Design,
    type Question,
    type Task,
  } from './lib/model';
  import type { DesignStore } from './lib/store.svelte';
  import References from './References.svelte';

  let { store }: { store: DesignStore } = $props();

  const design = $derived(store.design);
  const readonly = $derived(store.readonly);
  const elements = $derived(design.elements.map(({ id, name }) => ({ id, name })));
  const affectable = $derived([
    ...elements,
    ...design.elements.flatMap(({ name: owner, operations = [], fields = [] }) => [
      ...operations.map(({ id, name }) => ({ id, name })),
      ...fields.map(({ id, name }) => ({ id, name: `${owner}.${name}` })),
    ]),
  ]);
  const criteria = $derived(
    design.requirements.flatMap((item) => item.criteria.map(({ id, text }) => ({ id, name: text }))),
  );
  const decisions = $derived(design.decisions.map(({ id, title }) => ({ id, name: title })));
  const tasks = $derived(design.tasks.map(({ id, title }) => ({ id, name: title })));
  const commands = $derived(design.project.commands ?? []);

  const setDecision = (id: string, patch: Partial<Decision>, key?: string) =>
    store.change(updateDecision(design, id, patch), key && `${id}.${key}`);
  const setQuestion = (id: string, patch: Partial<Question>, key?: string) =>
    store.change(updateQuestion(design, id, patch), key && `${id}.${key}`);
  const setTask = (id: string, patch: Partial<Task>, key?: string) =>
    store.change(updateTask(design, id, patch), key && `${id}.${key}`);
  const setCommands = (next: typeof commands, key?: string) =>
    store.change(updateProject(design, { commands: next }), key && `commands.${key}`);

  /** Replaces one entry of a list. */
  const patched = <T,>(items: T[], index: number, patch: Partial<T>) =>
    items.map((item, i) => (i === index ? { ...item, ...patch } : item));
  const without = <T,>(items: T[], index: number) => items.filter((_, i) => i !== index);

  async function create([next, id]: [Design, string]) {
    store.change(next);
    await tick();
    document.getElementById(id)?.querySelector<HTMLElement>('input, textarea')?.focus();
  }
</script>

{#snippet removal(id: string)}
  {#if !readonly}
    <button class="button quiet" aria-label="{id} löschen" onclick={() => store.change(removeItems(design, [id]))}
      >Löschen</button
    >
  {/if}
{/snippet}

<div class="plan">
  <section id="requirements">
    <h1>Anforderungen</h1>
    <p class="note">Was die Software können muss, und woran man es erkennt.</p>
    {#each design.requirements as requirement (requirement.id)}
      <article id={requirement.id}>
        <header>
          <span class="id">{requirement.id}</span>
          <input
            class="cell title"
            aria-label="Titel von {requirement.id}"
            {readonly}
            value={requirement.title}
            oninput={(event) =>
              store.change(
                updateRequirement(design, requirement.id, { title: event.currentTarget.value }),
                `${requirement.id}.title`,
              )}
          />
          {@render removal(requirement.id)}
        </header>
        {#each requirement.criteria as criterion (criterion.id)}
          <div class="row" id={criterion.id}>
            <span class="id">{criterion.id}</span>
            <textarea
              class="cell"
              rows="1"
              aria-label="Kriterium {criterion.id}"
              {readonly}
              value={criterion.text}
              oninput={(event) =>
                store.change(updateCriterion(design, criterion.id, event.currentTarget.value), `${criterion.id}.text`)}
            ></textarea>
            {@render removal(criterion.id)}
          </div>
        {/each}
        {#if !readonly}
          <button class="button" onclick={() => create(addCriterion(design, requirement.id))}>Kriterium hinzufügen</button>
        {/if}
      </article>
    {/each}
    {#if !readonly}
      <button class="button" onclick={() => create(addRequirement(design))}>Anforderung hinzufügen</button>
    {/if}
  </section>

  <section id="decisions">
    <h1>Entscheidungen</h1>
    <p class="note">Warum es so ist und nicht anders.</p>
    {#each design.decisions as decision (decision.id)}
      <article id={decision.id}>
        <header>
          <span class="id">{decision.id}</span>
          <input
            class="cell title"
            aria-label="Titel von {decision.id}"
            {readonly}
            value={decision.title}
            oninput={(event) => setDecision(decision.id, { title: event.currentTarget.value }, 'title')}
          />
          {@render removal(decision.id)}
        </header>
        <label class="field">
          Begründung
          <textarea
            {readonly}
            value={decision.reason}
            oninput={(event) => setDecision(decision.id, { reason: event.currentTarget.value }, 'reason')}
          ></textarea>
        </label>
        {#each decision.alternatives as alternative, index (index)}
          <div class="pair">
            <label class="field">
              Verworfen
              <input
                {readonly}
                value={alternative.option}
                oninput={(event) =>
                  setDecision(
                    decision.id,
                    { alternatives: patched(decision.alternatives, index, { option: event.currentTarget.value }) },
                    `option${index}`,
                  )}
              />
            </label>
            <label class="field">
              Weil
              <input
                {readonly}
                value={alternative.rejectedBecause}
                oninput={(event) =>
                  setDecision(
                    decision.id,
                    { alternatives: patched(decision.alternatives, index, { rejectedBecause: event.currentTarget.value }) },
                    `because${index}`,
                  )}
              />
            </label>
            {#if !readonly}
              <button
                class="button quiet"
                onclick={() => setDecision(decision.id, { alternatives: without(decision.alternatives, index) })}
                >Entfernen</button
              >
            {/if}
          </div>
        {/each}
        <References
          label="Betrifft"
          options={affectable}
          value={decision.affects}
          {readonly}
          onchange={(affects) => setDecision(decision.id, { affects })}
        />
        {#if !readonly}
          <button
            class="button"
            onclick={() =>
              setDecision(decision.id, { alternatives: [...decision.alternatives, { option: '', rejectedBecause: '' }] })}
            >Alternative hinzufügen</button
          >
        {/if}
      </article>
    {/each}
    {#if !readonly}
      <button class="button" onclick={() => create(addDecision(design))}>Entscheidung hinzufügen</button>
    {/if}
  </section>

  <section id="questions">
    <h1>Fragen</h1>
    <p class="note">Was noch offen ist, und was schon geklärt wurde.</p>
    {#each design.questions as question (question.id)}
      <article id={question.id}>
        <header>
          <span class="id">{question.id}</span>
          <input
            class="cell title"
            aria-label="Frage {question.id}"
            {readonly}
            value={question.question}
            oninput={(event) => setQuestion(question.id, { question: event.currentTarget.value }, 'question')}
          />
          {@render removal(question.id)}
        </header>
        <label class="field">
          Antwort
          <textarea
            {readonly}
            value={question.answer ?? ''}
            placeholder="Noch offen"
            oninput={(event) => setQuestion(question.id, { answer: event.currentTarget.value }, 'answer')}
          ></textarea>
        </label>
        <label class="check">
          <input
            type="checkbox"
            disabled={readonly}
            checked={question.blocking}
            onchange={(event) => setQuestion(question.id, { blocking: event.currentTarget.checked })}
          />
          Muss vor dem Export geklärt sein
        </label>
        <References
          label="Führt zu"
          options={decisions}
          value={question.resultsIn ?? []}
          {readonly}
          onchange={(resultsIn) => setQuestion(question.id, { resultsIn })}
        />
      </article>
    {/each}
    {#if !readonly}
      <button class="button" onclick={() => create(addQuestion(design))}>Frage hinzufügen</button>
    {/if}
  </section>

  <section id="tasks">
    <h1>Aufgaben</h1>
    <p class="note">In welchen Schritten Claude Code die Software umsetzt. Aus jeder Aufgabe wird ein Prompt.</p>
    {#each design.tasks as task (task.id)}
      <article id={task.id}>
        <header>
          <span class="id">{task.id}</span>
          <input
            class="cell title"
            aria-label="Titel von {task.id}"
            {readonly}
            value={task.title}
            oninput={(event) => setTask(task.id, { title: event.currentTarget.value }, 'title')}
          />
          {@render removal(task.id)}
        </header>
        <label class="field">
          Ziel: Was danach funktioniert
          <textarea
            {readonly}
            value={task.goal}
            oninput={(event) => setTask(task.id, { goal: event.currentTarget.value }, 'goal')}
          ></textarea>
        </label>
        <References
          label="Baut"
          options={elements}
          value={task.builds}
          {readonly}
          onchange={(builds) => setTask(task.id, { builds })}
        />
        <References
          label="Weist nach"
          options={criteria}
          value={task.criteria}
          {readonly}
          onchange={(next) => setTask(task.id, { criteria: next })}
        />
        <References
          label="Kommt nach"
          options={tasks.filter(({ id }) => id !== task.id)}
          value={task.dependsOn}
          {readonly}
          onchange={(dependsOn) => setTask(task.id, { dependsOn })}
        />
        {#each task.constraints as constraint, index (index)}
          <div class="pair wide">
            <label class="field">
              Vorgabe
              <textarea
                rows="1"
                {readonly}
                value={constraint.text}
                oninput={(event) =>
                  setTask(
                    task.id,
                    { constraints: patched(task.constraints, index, { text: event.currentTarget.value }) },
                    `constraint${index}`,
                  )}
              ></textarea>
            </label>
            <label class="field">
              Folgt aus
              <input
                {readonly}
                value={constraint.source}
                placeholder="z. B. DEC-1"
                oninput={(event) =>
                  setTask(
                    task.id,
                    { constraints: patched(task.constraints, index, { source: event.currentTarget.value }) },
                    `source${index}`,
                  )}
              />
            </label>
            {#if !readonly}
              <button
                class="button quiet"
                onclick={() => setTask(task.id, { constraints: without(task.constraints, index) })}>Entfernen</button
              >
            {/if}
          </div>
        {/each}
        {#if !readonly}
          <button
            class="button"
            onclick={() => setTask(task.id, { constraints: [...task.constraints, { text: '', source: '' }] })}
            >Vorgabe hinzufügen</button
          >
        {/if}
        <label class="field">
          Nicht Teil dieser Aufgabe
          <textarea
            {readonly}
            value={task.outOfScope}
            oninput={(event) => setTask(task.id, { outOfScope: event.currentTarget.value }, 'outOfScope')}
          ></textarea>
        </label>
        <label class="field">
          Nachweis: Was Claude ausführt und zeigt
          <textarea
            {readonly}
            value={task.verify}
            oninput={(event) => setTask(task.id, { verify: event.currentTarget.value }, 'verify')}
          ></textarea>
        </label>
      </article>
    {/each}
    {#if !readonly}
      <button class="button" onclick={() => create(addTask(design))}>Aufgabe hinzufügen</button>
    {/if}
  </section>

  <section id="commands">
    <h1>Befehle</h1>
    <p class="note">Womit man die fertige Software prüft und startet. Claude Code liest sie in jeder Sitzung.</p>
    {#each commands as command, index (index)}
      <div class="pair">
        <label class="field">
          Wofür
          <input
            {readonly}
            value={command.name}
            placeholder="z. B. Alles prüfen"
            oninput={(event) =>
              setCommands(patched(commands, index, { name: event.currentTarget.value }), `name${index}`)}
          />
        </label>
        <label class="field">
          Befehl
          <input
            {readonly}
            value={command.command}
            placeholder="z. B. npm run check"
            oninput={(event) =>
              setCommands(patched(commands, index, { command: event.currentTarget.value }), `command${index}`)}
          />
        </label>
        {#if !readonly}
          <button class="button quiet" onclick={() => setCommands(without(commands, index))}>Entfernen</button>
        {/if}
      </div>
    {/each}
    {#if !readonly}
      <button class="button" onclick={() => setCommands([...commands, { name: '', command: '' }])}
        >Befehl hinzufügen</button
      >
    {/if}
  </section>
</div>

<style>
  .plan {
    display: grid;
    align-content: start;
    justify-items: center;
    gap: 3rem;
    height: 100%;
    padding: 1.5rem;
    overflow-y: auto;
  }

  section,
  article {
    display: grid;
    justify-items: start;
    gap: 0.75rem;
    width: 100%;
    min-width: 0;
  }

  section {
    max-width: 52rem;
  }

  article {
    padding: 0.9rem 1rem;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: var(--sheet);
  }

  article > :global(*) {
    max-width: 100%;
  }

  h1 {
    font-size: 1.5rem;
    line-height: 1.25;
  }

  header,
  .row,
  .field {
    width: 100%;
  }

  header,
  .row {
    display: grid;
    grid-template-columns: 4.5rem minmax(0, 1fr) auto;
    align-items: baseline;
    gap: 0.5rem;
  }

  .title {
    font-weight: 600;
  }

  textarea.cell {
    resize: vertical;
    field-sizing: content;
  }

  .field > textarea {
    min-height: 0;
  }

  .id,
  .note {
    font-size: 0.875rem;
    color: var(--ink-soft);
  }

  .pair {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) auto;
    align-items: end;
    gap: 0.5rem;
    width: 100%;
  }

  .pair.wide {
    grid-template-columns: minmax(0, 1fr) 8rem auto;
  }

  .check {
    display: flex;
    gap: 0.5rem;
    font-size: 0.9375rem;
  }

  @media (max-width: 40rem) {
    .plan {
      padding: 1rem 0.75rem;
    }

    .pair,
    .pair.wide {
      grid-template-columns: minmax(0, 1fr);
      justify-items: start;
    }
  }
</style>
