import type { Design } from './model';

export interface Summary {
  id: string;
  name: string;
  updatedAt: string;
}

export interface StoredDesign {
  id: string;
  version: number;
  document: Design;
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

export const api = {
  session: () => send<void>('GET', '/session'),
  login: (password: string) => send<void>('POST', '/login', { password }),
  logout: () => send<void>('POST', '/logout'),
  list: () => send<Summary[]>('GET', '/designs'),
  create: (document: Design) => send<{ id: string; version: number }>('POST', '/designs', { document }),
  importFrom: (url: string) =>
    send<{ id: string; warnings: string[] }>('POST', '/designs/import', { url }),
  read: (id: string) => send<StoredDesign>('GET', `/designs/${id}`),
  update: (id: string, version: number, document: Design) =>
    send<{ version: number }>('PUT', `/designs/${id}`, { version, document }),
  remove: (id: string) => send<void>('DELETE', `/designs/${id}`),
};
