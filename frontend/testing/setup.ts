import { cleanup } from '@testing-library/react';
import { afterAll, afterEach, beforeAll, beforeEach, vi } from 'vitest';
import { server, useBrowserLanguages } from './backend';

beforeAll(() => {
  server.listen({ onUnhandledFrame: 'error' });
});

beforeEach(() => {
  // jsdom has no scrolling; the router restores it on navigation.
  vi.spyOn(window, 'scrollTo').mockImplementation(() => undefined);
  useBrowserLanguages('en-GB');
});

afterEach(() => {
  cleanup();
  server.resetHandlers();
  window.localStorage.clear();
});

afterAll(() => {
  server.close();
});
