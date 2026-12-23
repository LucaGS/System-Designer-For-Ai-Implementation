<script lang="ts">
  import type { Assistant, Message } from './lib/assist.svelte';

  let {
    assistant,
    place,
    empty,
    onaccept,
  }: { assistant: Assistant; place: string; empty: boolean; onaccept: () => void } = $props();

  const SIGNS = { added: 'Neu', changed: 'Geändert', removed: 'Entfernt' };
  const STATES = { open: '', accepted: 'Übernommen', rejected: 'Abgelehnt' };
  const suggestions = $derived(
    empty
      ? ['Hilf mir, meine Idee zu schärfen. Stelle mir dafür die wichtigsten Fragen.']
      : [
          'Finde Lücken und Widersprüche im Entwurf und schlage vor, wie man sie behebt.',
          'Teile die Umsetzung in Aufgaben ein, sodass der Export möglich ist.',
          'Vereinfache den Entwurf, wo er komplizierter ist als nötig.',
        ],
  );

  let text = $state('');
  let answers = $state<Record<number, string>>({});
  let list = $state<HTMLElement>();
  const last = $derived(assistant.messages.at(-1));

  $effect(() => {
    // Whenever something new appears.
    const news = [...assistant.messages, ...assistant.steps, assistant.error, assistant.busy].some(Boolean);
    list?.scrollTo({ top: list.scrollHeight });
    // In narrow windows the whole panel scrolls, not the list.
    if (news) list?.lastElementChild?.scrollIntoView({ block: 'nearest' });
  });

  async function ask(message: string) {
    if (!message.trim() || assistant.busy || assistant.open) return;
    text = '';
    if (!(await assistant.ask(message.trim(), place)) && !text) text = message;
  }

  function handleKey(event: KeyboardEvent) {
    if (event.key !== 'Enter' || event.shiftKey || event.isComposing) return;
    event.preventDefault();
    void ask(text);
  }

  function sendAnswers(message: Message) {
    const given = message.questions.map((_, index) => answers[index] ?? '');
    answers = {};
    void assistant.answer(message, given, place);
  }
</script>

<div class="assist">
  <div class="messages" bind:this={list}>
    {#if assistant.messages.length === 0}
      <p class="note">
        Beschreibe, was du bauen oder ändern willst. Die KI arbeitet an einer Kopie, und du entscheidest danach, ob du
        das Ergebnis übernimmst.
      </p>
      {#each suggestions as suggestion (suggestion)}
        <button class="button suggestion" disabled={assistant.busy} onclick={() => ask(suggestion)}>{suggestion}</button>
      {/each}
    {/if}

    {#each assistant.messages as message, index (index)}
      <article class={message.role} aria-label={message.role === 'user' ? 'Du' : 'KI'}>
        {#if message.text}<p class="text">{message.text}</p>{/if}

        {#if message.proposal}
          {const proposal = $derived(message.proposal)}
          <section class="proposal">
            <h3>
              {proposal.differences.length === 1 ? '1 Änderung' : `${proposal.differences.length} Änderungen`}
              {#if proposal.state !== 'open'}<span class="note">{STATES[proposal.state]}</span>{/if}
            </h3>
            <details open={proposal.differences.length <= 12 && proposal.state === 'open'}>
              <summary>Im Einzelnen</summary>
              <ul>
                {#each proposal.differences as { type, id, title, details } (id)}
                  <li class={type}>
                    <span class="sign">{SIGNS[type]}</span>
                    <span>{title}</span>
                    {#each details as detail, i (i)}<span class="note detail">{detail}</span>{/each}
                  </li>
                {/each}
              </ul>
            </details>
            {#if proposal.state === 'open'}
              <div class="actions">
                <button class="button primary" onclick={() => {
                    assistant.decide(message, true);
                    onaccept();
                  }}>Übernehmen</button>
                <button class="button" onclick={() => assistant.decide(message, false)}>Ablehnen</button>
              </div>
            {/if}
          </section>
        {/if}

        {#if message.questions.length > 0 && message === last && !message.answered && !assistant.open}
          <form
            onsubmit={(event) => {
              event.preventDefault();
              sendAnswers(message);
            }}
          >
            {#each message.questions as { question, options = [] }, i (i)}
              <fieldset>
                <legend>{question}</legend>
                {#each new Set(options) as option (option)}
                  <button
                    type="button"
                    class="button option"
                    aria-pressed={answers[i] === option}
                    onclick={() => (answers[i] = answers[i] === option ? '' : option)}>{option}</button
                  >
                {/each}
                <input
                  class="cell"
                  aria-label="Eigene Antwort"
                  placeholder="Eigene Antwort"
                  value={options.includes(answers[i] ?? '') ? '' : (answers[i] ?? '')}
                  oninput={(event) => (answers[i] = event.currentTarget.value)}
                />
              </fieldset>
            {/each}
            <button class="button primary" disabled={assistant.busy}>
              {Object.values(answers).some((answer) => answer.trim()) ? 'Antworten' : 'Alle offen lassen'}
            </button>
            <p class="note">Antworten und offene Fragen stehen danach im Plan.</p>
          </form>
        {:else if message.questions.length > 0}
          <ul>
            {#each message.questions as { question }, i (i)}<li>{question}</li>{/each}
          </ul>
        {/if}
      </article>
    {/each}

    {#if assistant.busy}
      <div class="busy" role="status">
        <p>{assistant.steps.at(-1) ?? 'Liest den Entwurf und denkt nach'} …</p>
        <p class="note">Ein ganzer Entwurf dauert einige Minuten.</p>
        <button class="button" onclick={() => assistant.stop()}>Abbrechen</button>
      </div>
    {/if}
    {#if assistant.error}
      <div role="alert">
        <p class="error">{assistant.error}</p>
        <p class="note">Am Entwurf hat sich nichts geändert.</p>
      </div>
    {/if}
  </div>

  <form
    class="input"
    onsubmit={(event) => {
      event.preventDefault();
      void ask(text);
    }}
  >
    <label class="field">
      Nachricht an die KI
      <textarea bind:value={text} onkeydown={handleKey} maxlength="20000"></textarea>
    </label>
    <div class="actions">
      <button class="button primary" disabled={assistant.busy || !!assistant.open || !text.trim()}>Senden</button>
      {#if assistant.messages.length > 0}
        <button type="button" class="button quiet" onclick={() => assistant.clear()}>Neues Gespräch</button>
      {/if}
    </div>
    {#if assistant.open}<p class="note">Entscheide zuerst über den Vorschlag.</p>{/if}
    <p class="note">Nachrichten, Entwurf und Regeln gehen an Google Gemini.</p>
  </form>
</div>

<style>
  .assist {
    display: grid;
    grid-template-rows: minmax(0, 1fr) auto;
    gap: 0.75rem;
    height: 100%;
  }

  .messages {
    display: grid;
    align-content: start;
    gap: 0.9rem;
    overflow-y: auto;
  }

  article,
  form,
  .proposal {
    display: grid;
    gap: 0.6rem;
    min-width: 0;
  }

  .text {
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  .user {
    padding: 0.6rem 0.75rem;
    border-radius: 8px;
    background: var(--paper);
  }

  .suggestion,
  .option {
    text-align: left;
  }

  .option[aria-pressed='true'] {
    border-color: var(--mark);
    background: var(--mark-soft);
  }

  .proposal {
    padding: 0.75rem;
    border: 1px solid var(--ink);
    border-radius: 8px;
  }

  h3 {
    display: flex;
    justify-content: space-between;
    font-size: 1rem;
  }

  summary {
    cursor: pointer;
  }

  ul {
    display: grid;
    gap: 0.4rem;
    margin: 0.5rem 0 0;
    padding: 0;
    list-style: none;
    font-size: 0.9375rem;
    overflow-wrap: anywhere;
  }

  .sign {
    margin-right: 0.35rem;
    font-weight: 600;
  }

  .removed .sign {
    color: var(--mark);
  }

  .note {
    font-size: 0.875rem;
    font-weight: 400;
    color: var(--ink-soft);
  }

  .detail {
    display: block;
  }

  fieldset {
    display: grid;
    gap: 0.4rem;
    margin: 0;
    padding: 0;
    border: 0;
  }

  legend {
    padding: 0 0 0.4rem;
    font-weight: 600;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }

  .busy {
    display: grid;
    justify-items: start;
    gap: 0.4rem;
  }

  .input {
    padding-top: 0.75rem;
    border-top: 1px solid var(--line);
  }

  .input textarea {
    max-height: 12rem;
  }

  @media (max-width: 60rem) {
    .assist {
      display: block;
      height: auto;
    }

    .messages {
      padding-bottom: 0.75rem;
    }
  }
</style>
