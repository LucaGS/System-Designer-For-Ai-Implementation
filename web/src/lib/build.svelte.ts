import { api, type BuildState } from './api';

const POLL_MS = 5000;

/** Follows how far Claude Code is with a design. */
export class BuildStore {
  readonly id: string;
  state = $state.raw<BuildState>();
  /** Counts the requests, so that a slow answer does not replace a newer one. */
  #latest = 0;

  constructor(id: string) {
    this.id = id;
  }

  async refresh() {
    const request = ++this.#latest;
    const next = await api.build(this.id);
    if (request === this.#latest) this.state = next;
  }

  /** Returns the function that stops it. */
  watch() {
    const look = () => void this.refresh().catch(() => {});
    look();
    const timer = setInterval(() => document.hidden || look(), POLL_MS);
    return () => clearInterval(timer);
  }
}
