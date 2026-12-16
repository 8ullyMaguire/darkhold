import { describe, expect, it } from 'vitest';

import { atlasPersonUrl, atlasSearchUrl, atlasTitleUrl } from './atlas';

describe('atlas links', () => {
  it('encodes titles so punctuation cannot break the query', () => {
    expect(atlasTitleUrl('The Salt Road')).toBe(
      'https://atlas.polarisocial.xyz/search?q=The%20Salt%20Road',
    );
    expect(atlasTitleUrl('A & B?')).toContain('A%20%26%20B%3F');
  });

  it('uses the Atlas person field and strips quotes from the name', () => {
    expect(atlasPersonUrl('Alice "Al" Smith')).toBe(
      'https://atlas.polarisocial.xyz/search?q=person%3A%22Alice%20Al%20Smith%22',
    );
  });

  it('keeps the base on search even for empty input', () => {
    expect(atlasSearchUrl('')).toBe('https://atlas.polarisocial.xyz/search?q=');
  });
});
