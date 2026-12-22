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

export class ApiError extends Error {
  constructor(
    readonly code: string,
    message: string,
  ) {
    super(message);
  }
}

async function send<T>(method: string, path: string, body?: unknown): Promise<T> {
  let response: Response;
  try {
    response = await fetch(`/api${path}`, {
      method,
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
  return response.status === 204 ? (undefined as T) : response.json();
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
  importFrom: (url: string) =>
    send<{ id: string; warnings: string[] }>('POST', '/designs/import', { url }),
  read: (id: string) => send<StoredDesign>('GET', `/designs/${id}`),
  update: (id: string, version: number, document: Design) =>
    send<{ version: number }>('PUT', `/designs/${id}`, { version, document }),
  remove: (id: string) => send<void>('DELETE', `/designs/${id}`),

  sharing: (id: string) => send<Sharing>('GET', `/designs/${id}/sharing`),
  share: (id: string, name: string, role: Role) =>
    send<void>('PUT', `/designs/${id}/shares`, { name, role }),
  unshare: (id: string, userId: string) => send<void>('DELETE', `/designs/${id}/shares/${userId}`),
  createPublicLink: (id: string) => send<{ token: string }>('PUT', `/designs/${id}/public-link`),
  removePublicLink: (id: string) => send<void>('DELETE', `/designs/${id}/public-link`),
  readPublic: (token: string) => send<{ document: Design }>('GET', `/public/${token}`),
};
