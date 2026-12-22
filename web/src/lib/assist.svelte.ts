import { ApiError, api, type AiQuestion } from './api';
import { differences, type Difference } from './diff';
import { addQuestion, updateQuestion, type Design } from './model';
import type { DesignStore } from './store.svelte';
import { callTool } from './tools';

const MAX_HISTORY = 20;
const MAX_HISTORY_LENGTH = 40_000;

export interface Proposal {
  /** The design the AI worked on, and what it made of it. */
  base: Design;
  design: Design;
  calls: { name: string; args: unknown }[];
  differences: Difference[];
  state: 'open' | 'accepted' | 'rejected';
}

export interface Message {
  role: 'user' | 'assistant';
  text: string;
  proposal?: Proposal;
  questions: AiQuestion[];
  /** Whether the user has dealt with the questions. */
  answered?: boolean;
}

/**
 * The design with the proposal applied. If it was edited since the AI looked at it, the AI's steps
 * are repeated on the new state. Returns nothing if that is not possible.
 */
export function applyProposal(current: Design, { base, design, calls }: Proposal): Design | undefined {
  if (current === base) return design;
  // Later steps name the IDs that earlier ones created, so these have to come out the same again.
  const sameIds = Object.keys(design.counters).every(
    (prefix) => design.counters[prefix] === base.counters[prefix] || current.counters[prefix] === base.counters[prefix],
  );
  if (!sameIds) return undefined;
  try {
    return calls.reduce((result, { name, args }) => callTool(result, name, args).design, current);
  } catch {
    return undefined;
  }
}

/** The conversation with the AI about the open design. It is not stored. */
export class Assistant {
  messages = $state.raw<Message[]>([]);
  /** What the AI has done so far for the running request. */
  steps = $state.raw<string[]>([]);
  busy = $state(false);
  error = $state('');

  readonly #store: DesignStore;
  #request: AbortController | undefined;

  constructor(store: DesignStore) {
    this.#store = store;
  }

  /** The proposal the user still has to decide on. */
  get open(): Message | undefined {
    return this.messages.find(({ proposal }) => proposal?.state === 'open');
  }

  /** Returns whether an answer came. */
  async ask(message: string, place: string): Promise<boolean> {
    const history = this.#history();
    const before = this.messages;
    const request = (this.#request = new AbortController());
    this.messages = [...before, { role: 'user', text: message, questions: [] }];
    this.steps = [];
    this.error = '';
    this.busy = true;
    try {
      await this.#store.flush();
      if (this.#store.saveState !== 'saved') {
        throw new Error('Der Entwurf muss erst gespeichert sein, bevor die KI ihn lesen kann.');
      }
      const base = this.#store.design;
      const answer = await api.assist(
        this.#store.id,
        { message, place, history, version: this.#store.version },
        (step) => (this.steps = this.steps.at(-1) === step ? this.steps : [...this.steps, step]),
        request.signal,
      );
      const changes = answer.design ? differences(base, answer.design) : [];
      const proposal: Proposal | undefined =
        answer.design && changes.length > 0
          ? { base, design: answer.design, calls: answer.calls, differences: changes, state: 'open' }
          : undefined;
      this.messages = [
        ...this.messages,
        { role: 'assistant', text: answer.reply, questions: answer.questions, ...(proposal && { proposal }) },
      ];
      return true;
    } catch (error) {
      this.messages = before;
      if (request.signal.aborted) return false;
      if (error instanceof ApiError && error.code === 'conflict') {
        this.error = 'Der Entwurf wurde gerade an anderer Stelle geändert. Versuche es gleich noch einmal.';
      } else this.error = (error as Error).message;
      return false;
    } finally {
      this.busy = false;
    }
  }

  stop() {
    this.#request?.abort();
  }

  /** Taking over a proposal is one step for undo. */
  decide(message: Message, accept: boolean) {
    const { proposal } = message;
    if (!proposal) return;
    if (accept) {
      const next = applyProposal(this.#store.design, proposal);
      if (!next) {
        this.error =
          'Du hast den Entwurf seitdem so geändert, dass der Vorschlag nicht mehr passt. Lehne ihn ab und frage noch einmal.';
        return;
      }
      this.#store.change(next);
    }
    this.error = '';
    this.#patch(message, { proposal: { ...proposal, state: accept ? 'accepted' : 'rejected' } });
  }

  /** Keeps the answers in the design. Questions without one stay open in it. */
  async answer(message: Message, answers: string[], place: string) {
    let design = this.#store.design;
    const given: string[] = [];
    message.questions.forEach(({ question, blocking = false }, index) => {
      const answer = answers[index]?.trim();
      const known = design.questions.find((item) => item.question === question);
      let id = known?.id;
      if (!id) [design, id] = addQuestion(design, question, blocking);
      if (!answer) return;
      design = updateQuestion(design, id, { answer });
      given.push(`${id} ${question}\n${answer}`);
    });
    this.#store.change(design);
    this.#patch(message, { answered: true });
    if (given.length > 0) await this.ask(`Meine Antworten:\n\n${given.join('\n\n')}`, place);
  }

  clear() {
    this.stop();
    this.messages = [];
    this.error = '';
  }

  #patch(message: Message, patch: Partial<Message>) {
    this.messages = this.messages.map((item) => (item === message ? { ...item, ...patch } : item));
  }

  #history() {
    const outcomes = { open: 'noch nicht entschieden', accepted: 'angenommen', rejected: 'abgelehnt' };
    const turns = this.messages.map(({ role, text, proposal, questions }) => ({
      role,
      text: [
        text,
        proposal &&
          `[Vorschlag, vom Nutzer ${outcomes[proposal.state]}: ${proposal.differences.map(({ title }) => title).join('; ')}]`,
        questions.length > 0 && `[Gefragt: ${questions.map(({ question }) => question).join(' ')}]`,
      ]
        .filter(Boolean)
        .join('\n')
        .slice(0, 8000),
    }));
    let recent = turns.slice(-MAX_HISTORY);
    while (recent.reduce((sum, { text }) => sum + text.length, 0) > MAX_HISTORY_LENGTH) recent = recent.slice(1);
    // A conversation starts with the user.
    return recent.slice(Math.max(0, recent.findIndex(({ role }) => role === 'user')));
  }
}
