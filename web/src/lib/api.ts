import type { Design } from './model';

export const MIN_PASSWORD = 12;

export const ROLES = ['viewer', 'editor', 'manager'] as const;
/** What someone may do with a design that was shared with them. */
export type Role = (typeof ROLES)[number];
/** Every level includes the ones before it. Only owners can delete a design. */
export type Access = Role | 'owner';

export const ROLE_NAMES: Record<Role, string> = {
  viewer: 'Nur lesen',
  editor: 'Bearbeiten',
  manager: 'Verwalten',
};

/** The signed-in user. */
export interface Me {
  id: string;
  name: string;
  isAdmin: boolean;
}

export interface Account extends Me {
  disabled: boolean;
  hasPassword: boolean;
}

export interface Sharing {
  owner: string;
  shares: { userId: string; name: string; role: Role }[];
  publicToken: string | null;
}

export interface Summary {
  id: string;
  name: string;
  updatedAt: string;
  owner: string;
  access: Access;
  /** Whether there is a public link. */
  public: boolean;
}

export interface StoredDesign {
  id: string;
  version: number;
  document: Design;
  access: Access;
}

export interface AiQuestion {
  question: string;
  options?: string[];
  blocking?: boolean;
}

export interface AiAnswer {
  reply: string;
  questions: AiQuestion[];
  /** What the AI made of the design. Missing if it changed nothing. */
  design: Design | null;
  /** The tool calls that led to it. */
  calls: { name: string; args: unknown }[];
}

export interface AiRequest {
  message: string;
  /** The version of the design that the AI should read. */
  version: number;
  place: string;
  history: { role: 'user' | 'assistant'; text: string }[];
}

export type BuildStatus = 'open' | 'working' | 'reported' | 'accepted';

/** The names of the tests for a criterion, by their result. */
export interface Tests {
  passed: string[];
  failed: string[];
  skipped: string[];
}

export interface Criterion {
  id: string;
  text: string;
  /** What Claude Code says. */
  evidence: string | null;
  /** What the latest test run says. */
  tests: Tests | null;
}

/** A released task and how far Claude Code is with it. */
export interface BuildTask {
  id: string;
  title: string;
  status: BuildStatus;
  /** Tasks that have to be done before. */
  waitsFor: string[];
  /** Of the task in the release, see `releaseTasks`. */
  fingerprint: string;
  /** Of the task as it was built. */
  builtFingerprint: string | null;
  summary: string | null;
  commit: string | null;
  updatedAt: string | null;
  criteria: Criterion[];
  questions: { id: string; question: string; answer: string | null }[];
}

export interface BuildState {
  released: { version: number; at: string; by: string; own: boolean } | null;
  /** The latest test run. */
  tests: { commit: string | null; branch: string | null; url: string | null; at: string } | null;
  tasks: BuildTask[];
  /** Whether this user can start Claude Code on GitHub from the app. */
  canStart: boolean;
}

/** A run of the workflow on GitHub that builds one task. */
export interface Run {
  id: number;
  url: string;
  /** `completed` when it has ended, anything else before. */
  status: string;
  conclusion: string | null;
}

/** What a key is for: changing designs, fetching the tasks of one or sending its test reports. */
export type Purpose = 'design' | 'build' | 'test';

/** A key for the MCP server. */
export interface Token {
  id: string;
  name: string;
  purpose: Purpose;
  /** Name of the only design the key reaches. */
  design: string | null;
  createdAt: string;
  lastUsedAt: string | null;
}

export class ApiError extends Error {
  constructor(
    readonly code: string,
    message: string,
  ) {
    super(message);
  }
}

async function send<T>(method: string, path: string, body?: unknown): Promise<T> {
  const response = await request(method, path, body);
  return response.status === 204 ? (undefined as T) : response.json();
}

async function request(method: string, path: string, body?: unknown, signal?: AbortSignal): Promise<Response> {
  let response: Response;
  try {
    response = await fetch(`/api${path}`, {
      method,
      ...(signal && { signal }),
      ...(body !== undefined && {
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify(body),
      }),
    });
  } catch {
    throw new ApiError('offline', 'Der Server ist nicht erreichbar.');
  }
  if (!response.ok) {
    const error = (await response.json().catch(() => undefined))?.error;
    throw new ApiError(
      error?.code ?? 'internal',
      error?.message ?? `Der Server hat mit dem Fehler ${response.status} geantwortet.`,
    );
  }
  return response;
}

/** Reads a stream of server-sent events, each with JSON as its data. */
export async function* readEvents(body: ReadableStream<Uint8Array>): AsyncGenerator<{ event: string; data: any }> {
  let rest = '';
  const decoder = new TextDecoder();
  const reader = body.getReader();
  for (;;) {
    const { done, value } = await reader.read();
    if (done) return;
    rest += decoder.decode(value, { stream: true });
    const blocks = rest.split('\n\n');
    rest = blocks.pop()!;
    for (const block of blocks) {
      const lines = block.split('\n');
      const read = (field: string) => lines.find((line) => line.startsWith(`${field}: `))?.slice(field.length + 2);
      const event = read('event');
      // Lines that start with a colon only keep the connection open.
      if (event) yield { event, data: JSON.parse(read('data') ?? 'null') };
    }
  }
}

/** Building a design takes minutes, so the server reports every step on the way to the answer. */
async function assist(id: string, body: AiRequest, onstep: (title: string) => void, signal: AbortSignal): Promise<AiAnswer> {
  const response = await request('POST', `/designs/${id}/assist`, body, signal);
  try {
    for await (const { event, data } of readEvents(response.body!)) {
      if (event === 'answer') return data;
      if (event === 'error') throw new ApiError(data.error.code, data.error.message);
      if (event === 'step') onstep(data);
    }
  } catch (error) {
    if (error instanceof ApiError) throw error;
  }
  throw new ApiError('offline', 'Die Verbindung ist abgebrochen. Frage noch einmal.');
}

/** Links carry their token after the #, so it does not end up in the logs of any server. */
export const linkTo = (kind: 'invite' | 'public', token: string) =>
  `${location.origin}/#${kind}-${token}`;

export const api = {
  session: () => send<Me>('GET', '/session'),
  login: (name: string, password: string) => send<void>('POST', '/login', { name, password }),
  logout: () => send<void>('POST', '/logout'),
  rename: (name: string) => send<void>('PUT', '/account/name', { name }),
  changePassword: (current: string, next: string) =>
    send<void>('PUT', '/account/password', { current, new: next }),
  invited: (token: string) => send<{ name: string }>('GET', `/password-links/${token}`),
  choosePassword: (token: string, password: string) =>
    send<void>('POST', `/password-links/${token}`, { password }),

  accounts: () => send<Account[]>('GET', '/users'),
  createAccount: (name: string) => send<{ token: string }>('POST', '/users', { name }),
  changeAccount: (id: string, patch: { isAdmin?: boolean; disabled?: boolean }) =>
    send<void>('PATCH', `/users/${id}`, patch),
  createPasswordLink: (id: string) => send<{ token: string }>('POST', `/users/${id}/password-link`),

  list: () => send<Summary[]>('GET', '/designs'),
  create: (document: Design) => send<{ id: string; version: number }>('POST', '/designs', { document }),
  /** What is in a repository, in the form of a design. */
  scan: (url: string) => send<{ document: Design; warnings: string[] }>('POST', '/designs/scan', { url }),
  importFrom: (url: string) =>
    send<{ id: string; warnings: string[] }>('POST', '/designs/import', { url }),
  read: (id: string) => send<StoredDesign>('GET', `/designs/${id}`),
  update: (id: string, version: number, document: Design) =>
    send<{ version: number }>('PUT', `/designs/${id}`, { version, document }),
  remove: (id: string) => send<void>('DELETE', `/designs/${id}`),
  version: (id: string) => send<{ version: number }>('GET', `/designs/${id}/version`),
  assist,

  tokens: () => send<Token[]>('GET', '/account/tokens'),
  createToken: (name: string, designId?: string, purpose: Purpose = 'design') =>
    send<{ token: string }>('POST', '/account/tokens', { name, designId, purpose }),
  removeToken: (id: string) => send<void>('DELETE', `/account/tokens/${id}`),

  build: (id: string) => send<BuildState>('GET', `/designs/${id}/build`),
  /** Lets Claude Code build this version of the design. */
  release: (id: string, version: number) => send<void>('PUT', `/designs/${id}/build`, { version }),
  setTaskStatus: (id: string, task: string, status: 'accepted' | 'open') =>
    send<void>('PATCH', `/designs/${id}/build/tasks/${task}`, { status }),
  answer: (id: string, question: string, answer: string) =>
    send<void>('PUT', `/designs/${id}/build/questions/${question}`, { answer }),

  latestRun: (id: string, repository: string) =>
    send<Run | null>('GET', `/designs/${id}/build/run?${new URLSearchParams({ repository })}`),
  startRun: (id: string, repository: string) => send<Run>('POST', `/designs/${id}/build/run`, { repository }),

  sharing: (id: string) => send<Sharing>('GET', `/designs/${id}/sharing`),
  share: (id: string, name: string, role: Role) =>
    send<void>('PUT', `/designs/${id}/shares`, { name, role }),
  unshare: (id: string, userId: string) => send<void>('DELETE', `/designs/${id}/shares/${userId}`),
  createPublicLink: (id: string) => send<{ token: string }>('PUT', `/designs/${id}/public-link`),
  removePublicLink: (id: string) => send<void>('DELETE', `/designs/${id}/public-link`),
  readPublic: (token: string) => send<{ document: Design }>('GET', `/public/${token}`),
};
