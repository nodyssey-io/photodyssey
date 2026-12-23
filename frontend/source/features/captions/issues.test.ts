import { describe, expect, it } from 'vitest';
import { mentionedType, replaceMention } from './issues';

describe('issues of a text', () => {
  it.each([
    ['[[Boat/Nina]]', 'Boat'],
    ['#[[Sailing boat/Nina|her]]', 'Sailing boat'],
    ['#Boat/Nina', 'Boat'],
  ])('reads the type of %j', (mention, type) => {
    expect(mentionedType(mention)).toBe(type);
  });

  it('writes the chosen ref in the same form', () => {
    const path = 'Country/France/City/Paris';
    expect(replaceMention('[[City/Paris]]', path)).toBe(`[[${path}]]`);
    expect(replaceMention('[[City/Paris|home]]', path)).toBe(`[[${path}|home]]`);
    expect(replaceMention('#[[City/Paris]]', path)).toBe(`#[[${path}]]`);
    expect(replaceMention('#City/Paris', path)).toBe(`#[[${path}]]`);
  });
});
