import { client } from '../../generated/client.gen';

client.setConfig({ baseUrl: window.location.origin });

export class ApiError extends Error {
  readonly code: string;
  readonly status: number | null;
  readonly retryAfterSeconds: number | null;

  constructor(code: string, status: number | null, retryAfterSeconds: number | null) {
    super(`API error: ${code}`);
    this.name = 'ApiError';
    this.code = code;
    this.status = status;
    this.retryAfterSeconds = retryAfterSeconds;
  }
}

interface ApiResult<TData> {
  data?: TData;
  error?: unknown;
  response?: Response;
}

/** Returns the data of a call to the generated client, or throws an ApiError. */
export async function callApi<TData>(call: Promise<ApiResult<TData>>): Promise<TData> {
  const { data, error, response } = await call;
  if (!response) throw new ApiError('network_error', null, null);
  if (response.ok) return data as TData;
  const code =
    typeof error === 'object' && error !== null && 'code' in error && typeof error.code === 'string'
      ? error.code
      : 'unknown';
  const retryAfter = Number.parseInt(response.headers.get('Retry-After') ?? '', 10);
  throw new ApiError(code, response.status, Number.isNaN(retryAfter) ? null : retryAfter);
}
