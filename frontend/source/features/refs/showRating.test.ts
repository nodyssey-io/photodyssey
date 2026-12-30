import { QueryClient } from '@tanstack/react-query';
import { describe, expect, it } from 'vitest';
import { showRating } from './showRating';

const month = () => ({
  items: [
    { identifier: 'a', rating: 0 },
    { identifier: 'b', rating: 2 },
  ],
});

const ratings = (client: QueryClient, key: unknown[]) =>
  client.getQueryData<ReturnType<typeof month>>(key)?.items.map((item) => item.rating);

describe('stars shown before the answer', () => {
  it('rates the listed photos wherever they are loaded', async () => {
    const client = new QueryClient();
    const key = ['timeline-month', '2026-07', 'some view', 'descending'];
    client.setQueryData(key, month());
    client.setQueryData(['media', 'a'], { identifier: 'a', rating: 0 });
    await showRating(client, { kind: 'list', identifiers: ['a'] }, 4);
    expect(ratings(client, key)).toEqual([4, 2]);
    expect(client.getQueryData(['media', 'a'])).toEqual({ identifier: 'a', rating: 4 });
    expect(client.getQueryData(['media', 'b'])).toBeUndefined();
  });

  it('keeps a selection of everything to its own view, without the excluded', async () => {
    const client = new QueryClient();
    const own = ['timeline-month', '2026-07', '|||||', 'descending'];
    const other = ['timeline-month', '2026-07', '2026|||||', 'descending'];
    client.setQueryData(own, month());
    client.setQueryData(other, month());
    await showRating(
      client,
      { kind: 'filter', date: null, refs: [], direct: false, excluded: ['b'] },
      5,
    );
    expect(ratings(client, own)).toEqual([5, 2]);
    expect(ratings(client, other)).toEqual([0, 2]);
  });
});
