import { ApiError, api, type StoredDesign } from './api';
import type { Design } from './model';
import { upgrade } from './upgrade';

const SAVE_DELAY_MS = 800;
const RETRY_DELAY_MS = 5000;
const MAX_UNDO_STEPS = 200;

export type SaveState = 'saved' | 'pending' | 'failed' | 'conflict' | 'signed-out' | 'no-access';

/** Holds the open design, its undo history and saves it in the background. */
export class DesignStore {
  readonly id: string;
  /** Without the right to edit, every change is ignored. */
  readonly readonly: boolean;
  design = $state.raw() as Design;
  saveState = $state<SaveState>('saved');
  saveError = $state('');

  #past = $state.raw<Design[]>([]);
  #future = $state.raw<Design[]>([]);
  #lastMergeKey: string | undefined;
  #version: number;
  #savedDesign: Design;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #saving: Promise<void> | undefined;

  constructor(stored: StoredDesign) {
    this.id = stored.id;
    this.readonly = stored.access === 'viewer';
    this.design = upgrade(stored.document);
    this.#version = stored.version;
    this.#savedDesign = this.design;
  }

  get canUndo() {
    return this.#past.length > 0;
  }

  get canRedo() {
    return this.#future.length > 0;
  }

  /** Changes in a row with the same `mergeKey`, such as typing in one field, are one undo step. */
  change(next: Design, mergeKey?: string) {
    if (this.readonly) return;
    if (mergeKey === undefined || mergeKey !== this.#lastMergeKey) {
      this.#past = [...this.#past, this.design].slice(-MAX_UNDO_STEPS);
    }
    this.#lastMergeKey = mergeKey;
    this.#future = [];
    this.#show(next);
  }

  undo() {
    const previous = this.#past.at(-1);
    if (!previous) return;
    this.#past = this.#past.slice(0, -1);
    this.#future = [...this.#future, this.design];
    this.#lastMergeKey = undefined;
    this.#show(previous);
  }

  redo() {
    const next = this.#future.at(-1);
    if (!next) return;
    this.#future = this.#future.slice(0, -1);
    this.#past = [...this.#past, this.design];
    this.#lastMergeKey = undefined;
    this.#show(next);
  }

  /** Saves what is still unsaved right away. */
  async flush() {
    clearTimeout(this.#timer);
    await this.#saving;
    if (this.design !== this.#savedDesign) await this.#save();
  }

  /** Resolves a conflict in favour of this window. */
  async overwrite() {
    try {
      this.#version = (await api.read(this.id)).version;
    } catch (error) {
      this.saveError = (error as Error).message;
      return;
    }
    await this.#save();
  }

  #show(design: Design) {
    this.design = design;
    if (['conflict', 'signed-out', 'no-access'].includes(this.saveState)) return;
    this.saveState = 'pending';
    this.#schedule(SAVE_DELAY_MS);
  }

  #schedule(delay: number) {
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => {
      // A running save schedules the next one itself when it is done.
      if (!this.#saving) void this.#save();
    }, delay);
  }

  #save(): Promise<void> {
    this.#saving = this.#send().finally(() => (this.#saving = undefined));
    return this.#saving;
  }

  async #send() {
    const design = this.design;
    try {
      const { version } = await api.update(this.id, this.#version, design);
      this.#version = version;
      this.#savedDesign = design;
      this.saveError = '';
      if (this.design === design) this.saveState = 'saved';
      else {
        this.saveState = 'pending';
        this.#schedule(SAVE_DELAY_MS);
      }
    } catch (error) {
      const code = error instanceof ApiError ? error.code : 'internal';
      this.saveError = (error as Error).message;
      if (code === 'conflict') this.saveState = 'conflict';
      else if (code === 'unauthorized') this.saveState = 'signed-out';
      else if (code === 'forbidden' || code === 'not_found') this.saveState = 'no-access';
      else {
        this.saveState = 'failed';
        this.#schedule(RETRY_DELAY_MS);
      }
    }
  }

  dispose() {
    clearTimeout(this.#timer);
  }
}
