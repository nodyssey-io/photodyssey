import { describe, expect, it } from 'vitest';
import { folderAncestors, folderPath, searchFolders } from './folders';

const leaf = { key: 'source/trip/day', name: 'day', count: 1, children: [] };
const folders = [
  {
    key: 'source',
    name: 'Photos',
    count: 1,
    children: [{ key: 'source/trip', name: 'trip', count: 1, children: [leaf] }],
  },
];

describe('folders', () => {
  it('names a folder from its source directory down', () => {
    expect(folderPath(folders, 'source/trip/day')).toEqual(['Photos', 'trip', 'day']);
    expect(folderPath(folders, 'source/gone')).toEqual([]);
  });

  it('finds folders by their own name', () => {
    expect(searchFolders(folders, 'DÁY')).toEqual([
      { key: 'source/trip/day', name: 'day', count: 1, parents: 'trip, Photos' },
    ]);
    expect(searchFolders(folders, ' ')).toEqual([]);
  });

  it('unfolds what holds the chosen folder', () => {
    expect(folderAncestors('source/trip/day')).toEqual(['source', 'source/trip']);
    expect(folderAncestors('source')).toEqual([]);
  });
});
