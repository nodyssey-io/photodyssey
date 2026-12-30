// The refs, captions and mass operations of the contract, played in memory over the synthetic
// library. Its parser of texts only knows what the tests write: the real one is the backend.

import type {
  AnnotatedText,
  ContentNode,
  MediaAction,
  MediaSelection,
  RefLabel,
  RefOrigin,
  RefType,
} from '../../source/generated/types.gen.ts';
import { identifierOf, numberOf, type SyntheticLibrary } from './syntheticLibrary.ts';

const TYPES: [string, string, RefType['icon'], RefType['color']][] = [
  ['Album', 'Album', 'album', 'blue'],
  ['Person', 'Personne', 'person', 'orange'],
  ['Country', 'Pays', 'country', 'green'],
  ['Region', 'Région', 'region', 'teal'],
  ['City', 'Ville', 'city', 'purple'],
  ['Place', 'Lieu', 'place', 'red'],
  ['Event', 'Événement', 'event', 'pink'],
  ['Activity', 'Activité', 'activity', 'yellow'],
  ['Animal', 'Animal', 'animal', 'orange'],
  ['Photographer', 'Photographe', 'photographer', 'gray'],
  ['Keyword', 'Mot-clé', 'keyword', 'gray'],
  ['Camera', 'Appareil', 'camera', 'gray'],
  ['Lens', 'Objectif', 'lens', 'gray'],
];

interface MockRef {
  identifier: string;
  refType: string;
  name: string;
  parent: string | null;
  aliases: string[];
  description: string;
  revision: number;
  cover: number | null;
  sortOrder?: RefType['sortOrder'] | null;
  grouping?: RefType['grouping'] | null;
}

interface Caption {
  raw: string;
  revision: number;
}

interface Annotations {
  attached: Set<string>;
  caption: Caption;
  rating: number;
}

interface Answer {
  status: number;
  body?: unknown;
}

export const refIdentifier = (number: number) =>
  `10000000-0000-4000-8000-${String(number).padStart(12, '0')}`;

const folded = (text: string) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

const problem = (status: number, code: string): Answer => ({
  status,
  body: { type: 'about:blank', title: code, status, code },
});

export class MockRefs {
  private readonly library: () => SyntheticLibrary;
  types: RefType[] = TYPES.map(([key, french, icon, color]) => ({
    key,
    builtIn: true,
    names: { en: key, fr: french },
    icon,
    color,
    visibleToGuests: key !== 'Album',
    refCount: 0,
    sortOrder: key === 'Album' ? 'ascending' : 'descending',
    grouping: 'month',
  }));
  refs: MockRef[] = [];
  /** Refs attached by hand, by item number. */
  private readonly attached = new Map<number, Set<string>>();
  private readonly captions = new Map<number, Caption>();
  /** Stars by item number; none for the others. */
  private readonly ratings = new Map<number, number>();
  private readonly operations = new Map<
    string,
    { previous: Map<number, Annotations>; undone: boolean }
  >();
  private next = 100;
  /** Refs with a share link, and items that are never shared: kept by the mock of sharing. */
  readonly shared = new Set<string>();
  readonly neverShared = new Set<number>();
  /** Bodies of the mass operations received. */
  readonly applied: { selection: MediaSelection; action: MediaAction }[] = [];

  constructor(library: () => SyntheticLibrary) {
    this.library = library;
    const add = (number: number, refType: string, name: string, parent: number | null = null) => {
      this.refs.push({
        identifier: refIdentifier(number),
        refType,
        name,
        parent: parent === null ? null : refIdentifier(parent),
        aliases: [],
        description: '',
        revision: 1,
        cover: null,
      });
    };
    add(1, 'Country', 'France');
    add(2, 'City', 'Paris', 1);
    add(3, 'Place', 'Le Marais', 2);
    add(4, 'Country', 'USA');
    add(5, 'City', 'Paris', 4);
    add(6, 'Country', 'Japan');
    add(7, 'City', 'Tokyo', 6);
    add(8, 'Person', 'Alice');
    add(9, 'Album', 'Japan 2026');
    add(10, 'Camera', 'Synthetic Camera X100');
    add(11, 'Lens', 'Synthetic 24-70 mm f/2.8');
    this.find(refIdentifier(6))?.aliases.push('Japon');
    const album = this.find(refIdentifier(9));
    if (album) {
      album.description =
        'Two weeks with [[Person/Alice]], mostly in [[City/Tokyo]].\n\n**Spring** of 2026.';
      album.cover = 3;
    }
    for (let number = 0; number < 12; number += 1) this.attach(number, refIdentifier(9));
    for (const number of [1, 2, 5]) this.attach(number, refIdentifier(8));
    for (const number of [2, 3]) this.attach(number, refIdentifier(3));
    this.captions.set(2, {
      raw: 'A walk with [[Person/Alice|my sister]] #[[Country/France/City/Paris]]',
      revision: 1,
    });
  }

  private attach(number: number, identifier: string) {
    const set = this.attached.get(number) ?? new Set();
    set.add(identifier);
    this.attached.set(number, set);
  }

  find(identifier: string): MockRef | undefined {
    return this.refs.find((each) => each.identifier === identifier);
  }

  captionOf(number: number): Caption {
    return this.captions.get(number) ?? { raw: '', revision: 0 };
  }

  ratingOf(number: number): number {
    return this.ratings.get(number) ?? 0;
  }

  /** As a file would say when indexed. */
  rate(number: number, rating: number) {
    this.ratings.set(number, rating);
  }

  /** As another admin would. */
  writeCaption(number: number, raw: string) {
    this.captions.set(number, { raw, revision: this.captionOf(number).revision + 1 });
  }

  private ancestors(ref: MockRef): MockRef[] {
    const parent = ref.parent ? this.find(ref.parent) : undefined;
    return parent ? [...this.ancestors(parent), parent] : [];
  }

  label(ref: MockRef): RefLabel {
    return {
      identifier: ref.identifier,
      refType: ref.refType,
      name: ref.name,
      ancestors: this.ancestors(ref).map(({ identifier, refType, name }) => ({
        identifier,
        refType,
        name,
      })),
    };
  }

  private type(name: string): RefType | undefined {
    return this.types.find((each) =>
      [each.key, each.names.en, each.names.fr].some((one) => one && folded(one) === folded(name)),
    );
  }

  /** The ref named by the last pair of a path. */
  private resolve(path: string): MockRef | undefined {
    const parts = path.split('/');
    const type = this.type(parts.at(-2) ?? '');
    const name = folded(parts.at(-1) ?? '');
    const above = parts.length > 2 ? folded(parts.at(-3) ?? '') : null;
    return this.refs.find(
      (ref) =>
        ref.refType === type?.key &&
        folded(ref.name) === name &&
        (above === null || folded(this.ancestors(ref).at(-1)?.name ?? '') === above),
    );
  }

  private mentions(text: string): { match: RegExpExecArray; ref: MockRef }[] {
    const pattern = /(#?)\[\[([^\]|]+)(?:\|([^\]]*))?\]\]|#(\w+\/\w+)/g;
    const found: { match: RegExpExecArray; ref: MockRef }[] = [];
    for (let match = pattern.exec(text); match; match = pattern.exec(text)) {
      const ref = this.resolve(match[2] ?? match[4] ?? '');
      if (ref) found.push({ match, ref });
    }
    return found;
  }

  annotate(raw: string): AnnotatedText {
    const tags: RefLabel[] = [];
    const issues: AnnotatedText['issues'] = [];
    for (const match of raw.matchAll(/\[\[([^\]/|]+)\/[^\]]*\]\]/g)) {
      if (!this.type(match[1] ?? '')) {
        issues.push({
          start: match.index,
          end: match.index + match[0].length,
          code: 'unknown_ref_type',
          candidates: [],
        });
      }
    }
    let offset = 0;
    const content: ContentNode[] = raw.split(/\n\n+/).flatMap((paragraph) => {
      const children: ContentNode[] = [];
      const start = raw.indexOf(paragraph, offset);
      offset = start + paragraph.length;
      let written = 0;
      for (const { match, ref } of this.mentions(paragraph)) {
        const before = paragraph.slice(written, match.index).replaceAll('**', '');
        if (before) children.push({ kind: 'text', text: before });
        written = match.index + match[0].length;
        if (match[1] === '#' || match[4]) tags.push(this.label(ref));
        else {
          children.push({ kind: 'refLink', refNode: this.label(ref), label: match[3] ?? null });
        }
      }
      const rest = paragraph.slice(written).replaceAll('**', '');
      if (rest.trim()) children.push({ kind: 'text', text: rest });
      return children.length > 0 ? [{ kind: 'paragraph' as const, children }] : [];
    });
    return { raw, content, tags, issues };
  }

  /** How one item carries refs. */
  carried(number: number): Map<string, RefOrigin[]> {
    const carried = new Map<string, RefOrigin[]>();
    const add = (identifier: string, origin: RefOrigin) => {
      if (!this.find(identifier)) return;
      carried.set(identifier, [...(carried.get(identifier) ?? []), origin]);
    };
    for (const identifier of this.attached.get(number) ?? []) add(identifier, 'manual');
    for (const { ref } of this.mentions(this.captionOf(number).raw)) {
      add(ref.identifier, 'caption');
    }
    add(refIdentifier(10), 'metadata');
    add(refIdentifier(11), 'metadata');
    return carried;
  }

  below(identifier: string): Set<string> {
    const found = new Set([identifier]);
    for (const ref of this.refs) {
      if (this.ancestors(ref).some((each) => each.identifier === identifier)) {
        found.add(ref.identifier);
      }
    }
    return found;
  }

  test(refs: string[], direct: boolean): (number: number) => boolean {
    const wanted = refs.map((identifier, position) =>
      direct && position === refs.length - 1 ? new Set([identifier]) : this.below(identifier),
    );
    return (number) => {
      const carried = [...this.carried(number).keys()];
      return wanted.every((set) => carried.some((identifier) => set.has(identifier)));
    };
  }

  filter(search: URLSearchParams): ((number: number) => boolean) | 'unknown' | undefined {
    const refs = search.get('refs')?.split(',') ?? [];
    const rating = Number(search.get('rating') ?? 0);
    if (refs.length === 0 && !rating) return undefined;
    if (refs.some((identifier) => !this.find(identifier))) return 'unknown';
    const carries = this.test(refs, search.get('direct') === 'true');
    return (number) => carries(number) && this.ratingOf(number) >= rating;
  }

  private count(identifier: string): number {
    return this.library().numbers(null, this.test([identifier], false)).length;
  }

  private entry(ref: MockRef) {
    return {
      ...this.label(ref),
      mediaCount: this.count(ref.identifier),
      childCount: this.refs.filter((each) => each.parent === ref.identifier).length,
      aliases: ref.aliases,
      shared: this.sharedThrough(ref).length > 0,
    };
  }

  /** The ref itself or its ancestors, when they have a link. */
  private sharedThrough(ref: MockRef): MockRef[] {
    return [...this.ancestors(ref), ref].filter((each) => this.shared.has(each.identifier));
  }

  private sharedLabels(identifiers: Iterable<string>): RefLabel[] {
    const found = new Set<MockRef>();
    for (const identifier of identifiers) {
      const ref = this.find(identifier);
      if (ref) for (const each of this.sharedThrough(ref)) found.add(each);
    }
    return [...found].map((ref) => this.label(ref));
  }

  private refDetail(ref: MockRef) {
    return {
      ...this.entry(ref),
      description: this.annotate(ref.description),
      revision: ref.revision,
      cover: ref.cover === null ? null : this.library().item(ref.cover),
      sortOrder: ref.sortOrder ?? null,
      grouping: ref.grouping ?? null,
    };
  }

  detail(number: number) {
    const caption = this.captionOf(number);
    return {
      ...this.library().detail(number),
      caption: this.annotate(caption.raw),
      captionRevision: caption.revision,
      rating: this.ratingOf(number),
      neverShared: this.neverShared.has(number),
      sharedThrough: this.neverShared.has(number)
        ? []
        : this.sharedLabels(this.carried(number).keys()),
      refs: [...this.carried(number)].flatMap(([identifier, origins]) => {
        const ref = this.find(identifier);
        return ref ? [{ refNode: this.label(ref), origins }] : [];
      }),
    };
  }

  selected(selection: MediaSelection): number[] {
    if (selection.kind === 'list') return selection.identifiers.map(numberOf);
    const carries = this.test(selection.refs, selection.direct);
    const keep = (number: number) =>
      carries(number) && this.ratingOf(number) >= (selection.rating ?? 0);
    const excluded = new Set(selection.excluded);
    return this.library()
      .numbers(selection.date, keep)
      .filter((number) => !excluded.has(identifierOf(number)));
  }

  private summary(selection: MediaSelection) {
    const numbers = this.selected(selection);
    const counts = new Map<string, { items: number; detachable: number }>();
    const captions = new Set<string>();
    let captionedCount = 0;
    for (const number of numbers) {
      const caption = this.captionOf(number).raw;
      captions.add(caption);
      if (caption) captionedCount += 1;
      for (const [identifier, origins] of this.carried(number)) {
        const count = counts.get(identifier) ?? { items: 0, detachable: 0 };
        count.items += 1;
        if (origins.some((origin) => origin !== 'caption')) count.detachable += 1;
        counts.set(identifier, count);
      }
    }
    const [common = ''] = captions;
    const stars = new Set(numbers.map((number) => this.ratingOf(number)));
    const dates = numbers
      .flatMap((number) => this.library().item(number).capturedAtLocal ?? [])
      .sort();
    const [first] = dates;
    const last = dates.at(-1);
    return {
      itemCount: numbers.length,
      rating: stars.size === 1 ? [...stars][0] : null,
      captionedCount,
      neverSharedCount: numbers.filter((number) => this.neverShared.has(number)).length,
      commonCaption: captions.size === 1 && common ? this.annotate(common) : null,
      dateRange: first && last ? { first, last } : null,
      refCount: counts.size,
      refs: [...counts].flatMap(([identifier, { items, detachable }]) => {
        const ref = this.find(identifier);
        return ref
          ? [{ refNode: this.label(ref), itemCount: items, detachableCount: detachable }]
          : [];
      }),
    };
  }

  private apply(selection: MediaSelection, action: MediaAction) {
    if (action.kind === 'shiftDate' || action.kind === 'setDate') {
      throw new Error('Dates are only changed against the real backend');
    }
    this.applied.push({ selection, action });
    const previous = new Map<number, Annotations>();
    let stillCarriedCount = 0;
    for (const number of this.selected(selection)) {
      const before = {
        attached: new Set(this.attached.get(number)),
        caption: this.captionOf(number),
        rating: this.ratingOf(number),
      };
      let changed = false;
      if (action.kind === 'setRating') {
        changed = before.rating !== action.rating;
        this.ratings.set(number, action.rating);
      } else if (action.kind === 'caption') {
        const { raw } = before.caption;
        const text =
          action.mode === 'replace'
            ? action.text
            : action.mode === 'fillEmpty'
              ? raw || action.text
              : [raw, action.text].filter(Boolean).join('\n\n');
        if (text !== raw) {
          this.writeCaption(number, text);
          changed = true;
        }
      } else {
        const set = new Set(before.attached);
        for (const identifier of action.refs) {
          if (action.kind === 'attach' && !set.has(identifier)) {
            set.add(identifier);
            changed = true;
          }
          if (action.kind === 'detach') {
            changed = set.delete(identifier) || changed;
            if (this.carried(number).get(identifier)?.includes('caption')) stillCarriedCount += 1;
          }
        }
        this.attached.set(number, set);
      }
      if (changed) previous.set(number, before);
    }
    const sharedThrough = action.kind === 'attach' ? this.sharedLabels(action.refs) : [];
    if (previous.size === 0) {
      return { identifier: null, changedCount: 0, stillCarriedCount, sharedThrough: [] };
    }
    const identifier = `20000000-0000-4000-8000-${String((this.next += 1)).padStart(12, '0')}`;
    this.operations.set(identifier, { previous, undone: false });
    return { identifier, changedCount: previous.size, stillCarriedCount, sharedThrough };
  }

  private suggestions(text: string) {
    const wanted = folded(text);
    return this.refs
      .filter((ref) =>
        [ref.name, ...ref.aliases, `${ref.refType}/${ref.name}`].some((name) =>
          folded(name).includes(wanted),
        ),
      )
      .map((ref) => ({
        ...this.entry(ref),
        matchedAlias: ref.aliases.find((alias) => folded(alias).includes(wanted)) ?? null,
      }));
  }

  handle(
    method: string,
    path: string,
    search: URLSearchParams,
    body: () => unknown,
  ): Answer | null {
    const ok = (value: unknown, status = 200) => ({ status, body: value });
    if (path === '/ref-types' && method === 'GET') {
      return ok({
        refTypes: this.types.map((type) => ({
          ...type,
          refCount: this.refs.filter((ref) => ref.refType === type.key).length,
        })),
      });
    }
    if (path === '/ref-types') {
      const added = body() as Pick<
        RefType,
        'key' | 'names' | 'icon' | 'color' | 'sortOrder' | 'grouping'
      >;
      if (this.type(added.key)) return problem(409, 'ref_type_exists');
      const type = { ...added, builtIn: false, visibleToGuests: true, refCount: 0 };
      this.types.push(type);
      return ok(type, 201);
    }
    if (path.startsWith('/ref-types/') && method === 'PUT') {
      const key = decodeURIComponent(path.slice('/ref-types/'.length));
      const type = this.types.find((each) => each.key === key);
      return type ? ok(Object.assign(type, body())) : problem(404, 'not_found');
    }
    if (path.startsWith('/ref-types/') && method === 'DELETE') {
      const key = decodeURIComponent(path.slice('/ref-types/'.length));
      this.types.splice(
        this.types.findIndex((type) => type.key === key),
        1,
      );
      return { status: 204 };
    }
    if (path === '/refs' && method === 'GET') {
      const type = search.get('type');
      const refs = this.refs.filter(
        (ref) => ref.refType === type && !this.ancestors(ref).some((each) => each.refType === type),
      );
      return ok({ refs: refs.map((ref) => this.entry(ref)) });
    }
    if (path === '/refs') {
      const added = body() as { refType: string; name: string; parent: string | null };
      const homonym = this.refs.some(
        (ref) =>
          ref.refType === added.refType &&
          ref.parent === added.parent &&
          folded(ref.name) === folded(added.name),
      );
      if (homonym) return problem(409, 'ref_exists');
      const ref: MockRef = {
        ...added,
        identifier: refIdentifier((this.next += 1)),
        aliases: [],
        description: '',
        revision: 1,
        cover: null,
      };
      this.refs.push(ref);
      return ok(this.refDetail(ref), 201);
    }
    const one = /^\/refs\/([^/]+)(?:\/(\w+))?$/.exec(path);
    if (one) {
      const ref = this.find(one[1] ?? '');
      if (!ref) return problem(404, 'not_found');
      switch (one[2]) {
        case 'children':
          return ok({
            refs: this.refs
              .filter((each) => each.parent === ref.identifier)
              .map((each) => this.entry(each)),
          });
        case 'backlinks':
          return ok({
            refs: this.refs
              .filter((each) =>
                this.mentions(each.description).some((mention) => mention.ref === ref),
              )
              .map((each) => this.label(each)),
          });
        case 'counts': {
          const keep = this.filter(search);
          const carried = this.test([ref.identifier], false);
          const here = this.library().numbers(
            search.get('date'),
            (number) => carried(number) && (typeof keep !== 'function' || keep(number)),
          );
          return ok({ here: here.length, library: this.count(ref.identifier) });
        }
        case 'display':
          Object.assign(ref, body());
          return ok(this.refDetail(ref));
        case 'merge': {
          const { into } = body() as { into: string };
          const target = this.find(into);
          if (!target) return problem(404, 'not_found');
          for (const set of this.attached.values()) {
            if (set.delete(ref.identifier)) set.add(into);
          }
          target.aliases.push(ref.name);
          this.refs = this.refs.filter((each) => each !== ref);
          return ok(this.refDetail(target));
        }
      }
      if (method === 'DELETE') {
        for (const child of this.refs) {
          if (child.parent === ref.identifier) child.parent = ref.parent;
        }
        this.refs = this.refs.filter((each) => each !== ref);
        return { status: 204 };
      }
      if (method === 'PUT') {
        const change = body() as Omit<MockRef, 'identifier' | 'cover'> & { cover: string | null };
        if (change.revision !== ref.revision) return problem(409, 'revision_conflict');
        Object.assign(ref, change, {
          revision: ref.revision + 1,
          cover: change.cover === null ? null : numberOf(change.cover),
        });
        return ok(this.refDetail(ref));
      }
      return ok(this.refDetail(ref));
    }
    if (path === '/ref-suggestions') {
      return ok({ refs: this.suggestions(search.get('text') ?? '') });
    }
    if (path === '/text-previews') {
      return ok({ text: this.annotate((body() as { text: string }).text), newRefs: [] });
    }
    const caption = /^\/media\/([^/]+)\/caption$/.exec(path);
    if (caption) {
      const number = numberOf(caption[1] ?? '');
      const { text, revision } = body() as { text: string; revision: number };
      if (revision !== this.captionOf(number).revision) return problem(409, 'revision_conflict');
      this.writeCaption(number, text);
      return ok(this.detail(number));
    }
    if (path === '/selection-summaries') {
      return ok(this.summary((body() as { selection: MediaSelection }).selection));
    }
    if (path === '/media-operations') {
      const { selection, action } = body() as { selection: MediaSelection; action: MediaAction };
      return ok(this.apply(selection, action));
    }
    const undo = /^\/media-operations\/([^/]+)\/undo$/.exec(path);
    if (undo) {
      const operation = this.operations.get(undo[1] ?? '');
      if (!operation) return problem(404, 'not_found');
      if (operation.undone) return problem(409, 'operation_already_undone');
      operation.undone = true;
      for (const [number, before] of operation.previous) {
        this.attached.set(number, before.attached);
        this.writeCaption(number, before.caption.raw);
        this.ratings.set(number, before.rating);
      }
      return ok({ changedCount: operation.previous.size, skippedCount: 0 });
    }
    return null;
  }
}
