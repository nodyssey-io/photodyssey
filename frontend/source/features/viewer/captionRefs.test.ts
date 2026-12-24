import { expect, test } from 'vitest';
import { deepestRefs } from './captionRefs';

const ref = (identifier: string, refType: string, above: string[] = []) => ({
  identifier,
  refType,
  name: identifier,
  ancestors: above.map((each) => ({ identifier: each, refType: 'Country', name: each })),
});

test('only the deepest refs that the view does not say already are kept', () => {
  const refs = [
    ref('japan', 'Country'),
    ref('tokyo', 'City', ['japan']),
    ref('shinjuku', 'Place', ['japan', 'tokyo']),
    ref('victor', 'Person'),
    ref('album', 'Album'),
    ref('camera', 'Camera'),
  ];
  expect(deepestRefs(refs, ['album']).map((each) => each.identifier)).toEqual([
    'shinjuku',
    'victor',
  ]);
});
