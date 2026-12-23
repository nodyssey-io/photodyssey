import { describe, expect, it, vi } from 'vitest';
import { shareLinkOf, takeSecret } from './secret';

describe('the secret of a link', () => {
  const at = (hash: string) => ({ hash, pathname: '/share/abc', search: '?date=2026' });

  it('is taken out of the address', () => {
    const replaceState = vi.fn();
    expect(takeSecret(at('#s3cr3t'), { replaceState, state: { kept: true } })).toBe('s3cr3t');
    expect(replaceState).toHaveBeenCalledWith({ kept: true }, '', '/share/abc?date=2026');
  });

  it('is absent once used', () => {
    const replaceState = vi.fn();
    expect(takeSecret(at(''), { replaceState, state: null })).toBeNull();
    expect(replaceState).not.toHaveBeenCalled();
  });

  it('belongs to the link named by the path', () => {
    expect(shareLinkOf('/share/abc')).toBe('abc');
    expect(shareLinkOf('/share/abc/')).toBe('abc');
    expect(shareLinkOf('/share')).toBeNull();
    expect(shareLinkOf('/share/abc/def')).toBeNull();
  });
});
