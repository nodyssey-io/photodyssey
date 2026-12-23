import { QueryClient } from '@tanstack/react-query';
import { describe, expect, it } from 'vitest';
import { expectIndexingWork, pollingInterval } from './api';

const status = { pendingCount: 0, processedCount: 0, failedCount: 0 };

describe('following the indexing', () => {
  it('asks again only while there is work, or while some is awaited', () => {
    expect(pollingInterval(undefined)).toBe(false);
    expect(pollingInterval({ ...status, state: 'idle' })).toBe(false);
    expect(pollingInterval({ ...status, state: 'scanning' })).toBe(2000);
    expect(pollingInterval({ ...status, state: 'processing' })).toBe(2000);
    expect(pollingInterval({ ...status, state: 'paused' })).toBe(10_000);

    // Just after adding a directory, the server may not report its work yet.
    expectIndexingWork(new QueryClient());
    expect(pollingInterval({ ...status, state: 'idle' })).toBe(5000);
    expect(pollingInterval({ ...status, state: 'idle' }, Date.now() + 180_000)).toBe(false);
  });
});
