// The sharing part of the contract: what the owner does with share links, and what a guest of one
// of them is given. The real visibility rules are the backend's: these are only plausible.

import type {
  GuestContentNode,
  GuestRefDetail,
  GuestRefEntry,
  GuestRefLabel,
  GuestText,
  MediaSelection,
  NewShareLink,
  ShareLink,
  ShareLinkChange,
  ShareOptions,
  SharePreview,
  ContentNode,
  RefLabel,
} from '../../source/generated/types.gen.ts';
import type { MockRefs } from './mockRefs.ts';
import { numberOf, type SyntheticLibrary } from './syntheticLibrary.ts';

export const shareIdentifier = (number: number) =>
  `30000000-0000-4000-8000-${String(number).padStart(12, '0')}`;

export const SECRET = 'synthetic-secret-of-the-first-link';

export const DEFAULT_SHARE_OPTIONS: ShareOptions = {
  includeCaptions: true,
  includeRefTexts: false,
  includeCaptureDate: true,
  includeLocation: false,
  includeCameraMetadata: false,
  allowOriginalDownload: false,
};

export interface Answer {
  status: number;
  body?: unknown;
}

interface MockLink extends ShareLink {
  secret: string;
}

const problem = (status: number, code: string): Answer => ({
  status,
  body: { type: 'about:blank', title: code, status, code },
});

export class MockShares {
  links: MockLink[] = [];
  /** The links this browser holds a guest session of. */
  readonly sessions = new Set<string>();
  private next = 1;
  private readonly refs: MockRefs;
  private readonly library: () => SyntheticLibrary;

  constructor(refs: MockRefs, library: () => SyntheticLibrary) {
    this.refs = refs;
    this.library = library;
  }

  add(added: NewShareLink, secret = `synthetic-secret-${String(this.next)}`): MockLink {
    const ref = this.refs.find(added.refNode);
    if (!ref) throw new Error('An unknown ref was shared');
    const link: MockLink = {
      identifier: shareIdentifier(this.next),
      createdAt: '2026-12-01T09:00:00Z',
      expired: false,
      expiresAt: added.expiresAt,
      lastOpenedAt: null,
      name: added.name,
      options: added.options,
      refNode: this.refs.label(ref),
      secret,
    };
    this.next += 1;
    this.links.push(link);
    this.refs.shared.add(added.refNode);
    return link;
  }

  private told(link: MockLink): ShareLink {
    const shown: ShareLink & { secret?: string } = { ...link };
    delete shown.secret;
    return shown;
  }

  private address(link: MockLink) {
    return {
      address: `https://photos.example.org/share/${link.identifier}#${link.secret}`,
      shareLink: this.told(link),
    };
  }

  private forget(link: MockLink) {
    this.links = this.links.filter((each) => each !== link);
    // Its sessions go with it.
    this.sessions.delete(link.identifier);
    if (!this.links.some((each) => each.refNode.identifier === link.refNode.identifier)) {
      this.refs.shared.delete(link.refNode.identifier);
    }
  }

  private visible(root: string): number[] {
    const carried = this.refs.test([root], false);
    return this.library().numbers(
      null,
      (number) => carried(number) && !this.refs.neverShared.has(number),
    );
  }

  private hidden(label: Omit<RefLabel, 'ancestors'>, link: ShareLink): boolean {
    const root = link.refNode.identifier;
    if (this.refs.below(root).has(label.identifier)) return false;
    if (label.refType === 'Camera' || label.refType === 'Lens') {
      return !link.options.includeCameraMetadata;
    }
    return !this.refs.types.find((type) => type.key === label.refType)?.visibleToGuests;
  }

  private guestLabel(label: RefLabel, link: ShareLink): GuestRefLabel {
    return { ...label, ancestors: label.ancestors.filter((each) => !this.hidden(each, link)) };
  }

  /** Whether the ref has a text that only the option on the texts of other refs sends. */
  private hasOwnText(identifier: string, link: ShareLink): boolean {
    const ref = this.refs.find(identifier);
    if (!ref?.description || this.refs.below(link.refNode.identifier).has(identifier)) return false;
    return !this.hidden(this.refs.label(ref), link);
  }

  private videos(numbers: number[], link: ShareLink): number {
    return numbers.filter((number) => this.item(number, link).mediaKind === 'video').length;
  }

  private preview(root: string, options: ShareOptions): SharePreview {
    const ref = this.refs.find(root);
    if (!ref) throw new Error('An unknown ref was previewed');
    const numbers = this.visible(root);
    const link = { refNode: this.refs.label(ref), options } as ShareLink;
    const counts = new Map<string, number>();
    for (const number of numbers) {
      for (const identifier of this.refs.carried(number).keys()) {
        counts.set(identifier, (counts.get(identifier) ?? 0) + 1);
      }
    }
    return {
      itemCount: numbers.length,
      videoCount: this.videos(numbers, link),
      mentionedOnlyCount: 2,
      neverSharedCount: [...this.refs.neverShared].filter(this.refs.test([root], false)).length,
      refs: [...counts].flatMap(([identifier, itemCount]) => {
        const each = this.refs.find(identifier);
        if (!each) return [];
        const label = this.refs.label(each);
        return this.hidden(label, link)
          ? []
          : [
              {
                refNode: this.guestLabel(label, link),
                itemCount,
                hasText: this.hasOwnText(identifier, link),
              },
            ];
      }),
      refTextCount: [...counts.keys()].filter((identifier) => this.hasOwnText(identifier, link))
        .length,
    };
  }

  /** The routes of the admin application. */
  admin(method: string, path: string, search: URLSearchParams, body: () => unknown): Answer | null {
    if (path === '/share-links' && method === 'GET') {
      const wanted = search.get('ref');
      return {
        status: 200,
        body: {
          shareLinks: this.links
            .filter((link) => !wanted || link.refNode.identifier === wanted)
            .map((link) => this.told(link)),
        },
      };
    }
    if (path === '/share-links') {
      return { status: 201, body: this.address(this.add(body() as NewShareLink)) };
    }
    if (path === '/share-previews') {
      const { refNode, options } = body() as { refNode: string; options: ShareOptions };
      return { status: 200, body: this.preview(refNode, options) };
    }
    if (path === '/media-sharing') {
      const { selection, neverShared } = body() as {
        selection: MediaSelection;
        neverShared: boolean;
      };
      let changedCount = 0;
      for (const number of this.refs.selected(selection)) {
        if (this.refs.neverShared.has(number) === neverShared) continue;
        changedCount += 1;
        if (neverShared) this.refs.neverShared.add(number);
        else this.refs.neverShared.delete(number);
      }
      return { status: 200, body: { changedCount } };
    }
    const one = /^\/share-links\/([^/]+)(?:\/(\w+))?$/.exec(path);
    if (!one) return null;
    const link = this.links.find((each) => each.identifier === one[1]);
    if (!link) return problem(404, 'not_found');
    if (one[2] === 'preview') {
      this.sessions.add(link.identifier);
      return { status: 204 };
    }
    if (one[2] === 'address') {
      this.sessions.delete(link.identifier);
      link.secret = `${link.secret}-again`;
      return { status: 200, body: this.address(link) };
    }
    if (method === 'DELETE') {
      this.forget(link);
      return { status: 204 };
    }
    Object.assign(link, body() as ShareLinkChange);
    return { status: 200, body: this.told(link) };
  }

  private guestNodes(nodes: ContentNode[], link: ShareLink): GuestContentNode[] {
    return nodes.map((node): GuestContentNode => {
      if (node.kind === 'refLink') {
        return this.hidden(node.refNode, link)
          ? { kind: 'text', text: node.label ?? node.refNode.name }
          : { ...node, refNode: this.guestLabel(node.refNode, link) };
      }
      if (node.kind === 'paragraph') {
        return { kind: 'paragraph', children: this.guestNodes(node.children, link) };
      }
      return node as GuestContentNode;
    });
  }

  private guestText(raw: string, link: ShareLink): GuestText | null {
    if (!raw) return null;
    const { content, tags } = this.refs.annotate(raw);
    return {
      content: this.guestNodes(content, link),
      tags: tags.filter((tag) => !this.hidden(tag, link)).map((tag) => this.guestLabel(tag, link)),
    };
  }

  private item(number: number, link: ShareLink) {
    const item = this.library().item(number);
    return link.options.includeCaptureDate ? item : { ...item, capturedAtLocal: null };
  }

  private guestEntry(identifier: string, link: ShareLink): GuestRefEntry | null {
    const ref = this.refs.find(identifier);
    if (!ref || this.hidden(this.refs.label(ref), link)) return null;
    const carried = this.refs.test([identifier], false);
    return {
      ...this.guestLabel(this.refs.label(ref), link),
      mediaCount: this.visible(link.refNode.identifier).filter(carried).length,
      childCount: this.refs.refs.filter((each) => each.parent === identifier).length,
    };
  }

  private guestEntries(identifiers: string[], link: ShareLink): GuestRefEntry[] {
    return identifiers.flatMap((identifier) => {
      const entry = this.guestEntry(identifier, link);
      return entry && entry.mediaCount > 0 ? [entry] : [];
    });
  }

  private guestRef(identifier: string, link: ShareLink): GuestRefDetail | null {
    const ref = this.refs.find(identifier);
    const entry = this.guestEntry(identifier, link);
    if (!ref || !entry) return null;
    // Inside the share, texts go with the captions; elsewhere, text and cover have an option.
    const inside = this.refs.below(link.refNode.identifier).has(identifier);
    const { includeCaptions, includeRefTexts } = link.options;
    const sent = inside || includeRefTexts;
    return {
      ...entry,
      cover: sent && ref.cover !== null ? this.item(ref.cover, link) : null,
      text: (inside ? includeCaptions : includeRefTexts)
        ? this.guestText(ref.description, link)
        : null,
    };
  }

  /** The routes of a guest's application, under /api/guest/{identifier}. */
  guest(
    method: string,
    identifier: string,
    path: string,
    search: URLSearchParams,
    body: () => unknown,
  ): Answer {
    const link = this.links.find((each) => each.identifier === identifier && !each.expired);
    if (path === '/session') {
      if (!link || (body() as { secret: string }).secret !== link.secret) {
        return problem(404, 'share_not_available');
      }
      this.sessions.add(identifier);
      return { status: 204 };
    }
    if (!this.sessions.has(identifier)) return problem(401, 'share_session_required');
    if (!link) return problem(404, 'share_not_available');
    const root = link.refNode.identifier;
    const ok = (value: unknown) => ({ status: 200, body: value });
    const { options } = link;
    const visible = new Set(this.visible(root));
    const filtered = this.refs.filter(search);
    if (filtered === 'unknown') return problem(404, 'not_found');
    const keep = (number: number) => visible.has(number) && (filtered?.(number) ?? true);
    const date = search.get('date');
    const order = search.get('order') ?? undefined;

    if (path === '' && method === 'GET') {
      const detail = this.guestRef(root, link);
      if (!detail) return problem(404, 'share_not_available');
      const { cover, text, ...refNode } = detail;
      return ok({
        refNode,
        cover,
        text,
        itemCount: visible.size,
        videoCount: this.videos([...visible], link),
        sortOrder: 'ascending',
        grouping: 'month',
        options: {
          captions: options.includeCaptions,
          refTexts: options.includeRefTexts,
          captureDate: options.includeCaptureDate,
          location: options.includeLocation,
          cameraMetadata: options.includeCameraMetadata,
          originals: options.allowOriginalDownload,
        },
      });
    }
    if (path === '/view-refs') {
      const found = new Set(
        [...visible].filter(keep).flatMap((number) => [...this.refs.carried(number).keys()]),
      );
      const known = new Set([root, ...(search.get('refs')?.split(',') ?? [])]);
      return ok({
        refs: this.guestEntries(
          [...found].filter((each) => !known.has(each)),
          link,
        ),
      });
    }
    if (path === '/dates') return ok(this.library().dates(keep));
    if (path === '/timeline') {
      return ok(this.library().timeline(date, keep, order, search.get('days') === 'true'));
    }
    if (path.startsWith('/timeline/')) {
      const month = this.library().month(path.slice(10), date, keep, order);
      return ok({
        month: month.month,
        items: month.items.map((each) => this.item(numberOf(each.identifier), link)),
      });
    }
    const media = /^\/media\/([^/]+)$/.exec(path);
    if (media) {
      const number = numberOf(media[1] ?? '');
      if (!visible.has(number)) return problem(404, 'not_found');
      const detail = this.library().detail(number);
      const metadata = <T>(value: T) => (options.includeCameraMetadata ? value : null);
      return ok({
        ...this.item(number, link),
        captureOffsetMinutes: options.includeCaptureDate ? detail.captureOffsetMinutes : null,
        capturePrecision: options.includeCaptureDate ? detail.capturePrecision : null,
        captureDateUncertain: false,
        camera: metadata(detail.camera),
        lens: metadata(detail.lens),
        exposureTimeSeconds: metadata(detail.exposureTimeSeconds),
        aperture: metadata(detail.aperture),
        sensitivity: metadata(detail.sensitivity),
        focalLengthMillimetres: metadata(detail.focalLengthMillimetres),
        latitude: options.includeLocation ? detail.latitude : null,
        longitude: options.includeLocation ? detail.longitude : null,
        originalAvailable: options.allowOriginalDownload,
        caption: options.includeCaptions
          ? this.guestText(this.refs.captionOf(number).raw, link)
          : null,
        refs: [...this.refs.carried(number).keys()].flatMap((each) => {
          const ref = this.refs.find(each);
          if (!ref) return [];
          const label = this.refs.label(ref);
          return this.hidden(label, link) ? [] : [this.guestLabel(label, link)];
        }),
      });
    }
    if (path === '/ref-types') {
      const entries = this.guestEntries(
        this.refs.refs.map((ref) => ref.identifier),
        link,
      );
      return ok({
        refTypes: this.refs.types.flatMap((type) => {
          const refCount = entries.filter((each) => each.refType === type.key).length;
          if (refCount === 0) return [];
          const shown: Partial<typeof type> = { ...type };
          delete shown.visibleToGuests;
          return [{ ...shown, refCount }];
        }),
      });
    }
    if (path === '/refs') {
      const type = search.get('type');
      return ok({
        refs: this.guestEntries(
          this.refs.refs
            .filter((ref) => ref.refType === type && ref.parent === null)
            .concat(
              this.refs.refs.filter(
                (ref) =>
                  ref.refType === type &&
                  ref.parent !== null &&
                  this.refs.find(ref.parent)?.refType !== type,
              ),
            )
            .map((ref) => ref.identifier),
          link,
        ),
      });
    }
    const one = /^\/refs\/([^/]+)(\/children)?$/.exec(path);
    if (one) {
      if (one[2]) {
        return ok({
          refs: this.guestEntries(
            this.refs.refs.filter((each) => each.parent === one[1]).map((each) => each.identifier),
            link,
          ),
        });
      }
      const detail = this.guestRef(one[1] ?? '', link);
      return detail ? ok(detail) : problem(404, 'not_found');
    }
    return problem(404, 'not_found');
  }
}
