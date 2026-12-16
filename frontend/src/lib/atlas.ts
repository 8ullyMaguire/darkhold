export const ATLAS_BASE = 'https://atlas.polarisocial.xyz';

/** A general-realm Atlas search URL. Never an entity link and never an adult pack. */
export function atlasSearchUrl(query: string): string {
  return `${ATLAS_BASE}/search?q=${encodeURIComponent(query)}`;
}

/** Atlas full-text query for a work title. */
export function atlasTitleUrl(title: string): string {
  return atlasSearchUrl(title.trim());
}

/** Atlas credit search for a person name; quotes in the name cannot break the field. */
export function atlasPersonUrl(name: string): string {
  const safe = name.replaceAll('"', '').trim();
  return atlasSearchUrl(`person:"${safe}"`);
}
