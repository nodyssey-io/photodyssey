// The built application behind the security headers of the server, with the HTTP contract played
// by the test itself. These tests do not need the backend.

import { test as base, expect, type Page, type Route } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { extname, join, normalize } from 'node:path';
import { MockRefs } from './mockRefs.ts';
import { MockShares } from './mockShares.ts';
import { numberOf, ordinaryMonths, picture, SyntheticLibrary } from './syntheticLibrary.ts';

const frontend = join(import.meta.dirname, '..', '..');
const distribution = join(frontend, 'dist');

/** The policy as the server writes it, so that the tests cannot drift from it. */
function contentSecurityPolicy(): string {
  const source = readFileSync(
    join(frontend, '..', 'backend', 'src', 'http', 'security.rs'),
    'utf8',
  );
  const literal = /const CONTENT_SECURITY_POLICY: &str = "((?:[^"\\]|\\[\s\S])*)";/.exec(
    source,
  )?.[1];
  if (!literal) throw new Error('The Content-Security-Policy was not found in security.rs');
  return literal.replace(/\\\r?\n\s*/g, '');
}

const TYPES: Record<string, string> = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript',
  '.css': 'text/css',
};

async function serveDistribution(): Promise<Server> {
  const policy = contentSecurityPolicy();
  const server = createServer((request, response) => {
    const path = normalize(new URL(request.url ?? '/', 'http://localhost').pathname);
    const page = path.startsWith('/share/') ? '/share.html' : '/index.html';
    const file = path.startsWith('/assets/') ? path : page;
    readFile(join(distribution, file)).then(
      (content) => {
        response.writeHead(200, {
          'Content-Type': TYPES[extname(file)] ?? 'application/octet-stream',
          'Content-Security-Policy': policy,
        });
        response.end(content);
      },
      () => response.writeHead(404).end(),
    );
  });
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  return server;
}

export class MockBackend {
  library = new SyntheticLibrary(ordinaryMonths);
  /** Paths and queries of the calls received, to check what was asked for. */
  readonly requests: string[] = [];
  sourceDirectories = [
    {
      identifier: '11111111-1111-4111-8111-111111111111',
      path: '/photos/synthetic',
      itemCount: ordinaryMonths.reduce((sum, month) => sum + month.count, 0),
      annotatedItemCount: 0,
      state: 'available',
      scanning: false,
      lastScannedAt: new Date(Date.now() - 3 * 86_400_000).toISOString(),
    },
  ];
  readonly refs = new MockRefs(() => this.library);
  readonly shares = new MockShares(this.refs, () => this.library);
  indexing = { state: 'idle', pendingCount: 0, processedCount: 0, failedCount: 0 };
  failures: { path: string; reason: string }[] = [];

  async handle(route: Route): Promise<void> {
    const request = route.request();
    const url = new URL(request.url());
    const method = request.method();
    const path = url.pathname.replace('/api/admin', '');
    this.requests.push(`${method} ${path}${url.search}`);
    const json = (body: unknown, status = 200) => route.fulfill({ status, json: body });
    const empty = (status: number) => route.fulfill({ status, body: '' });
    const date = url.searchParams.get('date');
    const answerWith = ({ status, body }: { status: number; body?: unknown }) =>
      body === undefined ? empty(status) : json(body, status);
    const picturedAt = (image: RegExpExecArray) => {
      const number = numberOf(image[1] ?? '');
      const item = this.library.item(number);
      const side = image[2] === 'thumbnail' ? 400 : image[2] === 'preview' ? 1920 : 3840;
      const scale = side / Math.max(item.width, item.height);
      return route.fulfill({
        contentType: 'image/svg+xml',
        headers: { 'Cache-Control': 'private, max-age=31536000, immutable' },
        body: picture(number, Math.round(item.width * scale), Math.round(item.height * scale)),
      });
    };

    const guest = /^\/api\/guest\/([^/]+)(.*)$/.exec(url.pathname);
    if (guest) {
      const [, identifier = '', rest = ''] = guest;
      const image = /^\/media\/([^/]+)\/images\/(\w+)$/.exec(rest);
      if (image) {
        const open =
          this.shares.sessions.has(identifier) &&
          this.shares.links.some((link) => link.identifier === identifier && !link.expired);
        return open ? picturedAt(image) : empty(404);
      }
      return answerWith(
        this.shares.guest(method, identifier, rest, url.searchParams, () => request.postDataJSON()),
      );
    }

    if (path === '/session') {
      return json({
        account: {
          identifier: '22222222-2222-4222-8222-222222222222',
          username: 'alice',
          displayName: 'Alice',
          preferences: { language: null, regionalFormat: null, firstDayOfWeek: null },
        },
        expiresAt: '2030-01-01T00:00:00Z',
      });
    }
    if (path === '/dates') return json(this.library.dates());
    if (path === '/folders') {
      const trip = { key: 'source/trip', name: 'trip', count: 2, children: [] };
      return json({ folders: [{ key: 'source', name: 'photos', count: 3, children: [trip] }] });
    }
    const keep = this.refs.filter(url.searchParams);
    if (keep === 'unknown') {
      return json({ type: 'about:blank', title: 'not_found', status: 404, code: 'not_found' }, 404);
    }
    const order = url.searchParams.get('order') ?? undefined;
    if (path === '/timeline') {
      const days = url.searchParams.get('days') === 'true';
      return json(this.library.timeline(date, keep, order, days));
    }
    if (path.startsWith('/timeline/')) {
      const month = this.library.month(path.slice(10), date, keep, order);
      const items = month.items.map((item) => ({
        ...item,
        rating: this.refs.ratingOf(numberOf(item.identifier)),
        refTypes: [...this.refs.carried(numberOf(item.identifier)).keys()].flatMap(
          (each) => this.refs.find(each)?.refType ?? [],
        ),
      }));
      return json({ ...month, items });
    }
    const read = () => request.postDataJSON() as unknown;
    const answer =
      this.shares.admin(method, path, url.searchParams, read) ??
      this.refs.handle(method, path, url.searchParams, read);
    if (answer) return answerWith(answer);

    const image = /^\/media\/([^/]+)\/images\/(\w+)$/.exec(path);
    if (image) return picturedAt(image);
    const media = /^\/media\/([^/]+)$/.exec(path);
    if (media) return json(this.refs.detail(numberOf(media[1] ?? '')));

    if (path === '/source-directories' && method === 'GET') {
      return json({ sourceDirectories: this.sourceDirectories });
    }
    if (path === '/source-directories' && method === 'POST') {
      const { path: added } = request.postDataJSON() as { path: string };
      const directory = {
        identifier: '33333333-3333-4333-8333-333333333333',
        path: added,
        itemCount: 0,
        annotatedItemCount: 0,
        state: 'available',
        scanning: true,
        lastScannedAt: null as unknown as string,
      };
      this.sourceDirectories.push(directory);
      this.indexing = {
        state: 'processing',
        pendingCount: 1200,
        processedCount: 34,
        failedCount: 1,
      };
      this.failures = [{ path: `${added}/broken.heic`, reason: 'damaged' }];
      return json(directory, 201);
    }
    if (/^\/source-directories\/[^/]+\/scan$/.test(path)) return empty(202);
    if (path.startsWith('/source-directories/')) {
      this.sourceDirectories = this.sourceDirectories.filter(
        (directory) => !path.endsWith(directory.identifier),
      );
      return empty(204);
    }
    if (path === '/directory-entries') {
      const current = url.searchParams.get('path');
      return json(
        current === null
          ? { path: null, parent: null, directories: [{ name: '/photos', path: '/photos' }] }
          : {
              path: current,
              parent: null,
              directories:
                current === '/photos' ? [{ name: 'holidays', path: '/photos/holidays' }] : [],
            },
      );
    }
    if (path === '/indexing-status') {
      if (method === 'PUT') {
        const { paused } = request.postDataJSON() as { paused: boolean };
        this.indexing.state = paused ? 'paused' : 'processing';
      }
      return json(this.indexing);
    }
    if (path === '/indexing-failures') return json({ failures: this.failures });
    return json({ type: 'about:blank', title: 'not_found', status: 404, code: 'not_found' }, 404);
  }
}

interface Fixtures {
  backend: MockBackend;
  /** Console errors, refusals of the policy and exceptions: there must be none. */
  problems: string[];
}

export const test = base.extend<Fixtures, { applicationUrl: string }>({
  applicationUrl: [
    // eslint-disable-next-line no-empty-pattern -- Playwright reads the parameter to find fixtures
    async ({}, use) => {
      const server = await serveDistribution();
      await use(`http://127.0.0.1:${String((server.address() as AddressInfo).port)}`);
      server.closeAllConnections();
      server.close();
    },
    { scope: 'worker' },
  ],
  baseURL: async ({ applicationUrl }, use) => {
    await use(applicationUrl);
  },
  backend: async ({ context }, use) => {
    const backend = new MockBackend();
    await context.route('**/api/**', (route) => backend.handle(route));
    await use(backend);
  },
  problems: [
    async ({ context }, use) => {
      const problems: string[] = [];
      context.on('console', (entry) => {
        if (entry.type() === 'error' || entry.text().includes('Content Security Policy')) {
          problems.push(entry.text());
        }
      });
      context.on('weberror', (error) => problems.push(error.error().message));
      await use(problems);
      expect(problems).toEqual([]);
    },
    { auto: true },
  ],
});

export { expect };

export const grid = (page: Page) => page.getByTestId('grid');
export const viewer = (page: Page) => page.getByTestId('viewer');
export const cell = (page: Page, index: number) => page.locator(`#media-cell-${String(index)}`);
