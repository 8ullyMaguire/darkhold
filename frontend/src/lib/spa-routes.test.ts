/*
 * Parity between the client router's FIXED_ROUTES (router.ts) and the server's
 * copy (crates/app/src/spa_routes.rs). The server answers 404 for a path its
 * list does not name, so a route added only to the client would 404 in
 * production while every client test still passed.
 */
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const here = resolve(__dirname, '..', '..');
const router = readFileSync(resolve(here, 'src/lib/router.ts'), 'utf8');
const rust = readFileSync(resolve(here, '..', 'crates/app/src/spa_routes.rs'), 'utf8');

function fixedRoutesIn(source: string): string[] {
  const block = source.slice(source.indexOf('const FIXED_ROUTES'), source.indexOf('};', source.indexOf('const FIXED_ROUTES')));
  return [...block.matchAll(/^\s*'([^']+)':/gm)].map((m) => m[1]);
}

function rustConst(source: string, name: string): string[] {
  const at = source.indexOf(`pub const ${name}`);
  const block = source.slice(at, source.indexOf('];', at));
  return [...block.matchAll(/"([^"]+)"/g)].map((m) => m[1]).filter((p) => p !== '');
}

function exactRoutesIn(source: string): string[] {
  return [...source.matchAll(/normalised === '([^']+)'/g)].map((m) => m[1]);
}

describe('the server knows the client router', () => {
  it('lists every FIXED_ROUTES path', () => {
    const client = fixedRoutesIn(router).sort();
    const server = rustConst(rust, 'FIXED').sort();
    expect(server).toEqual(client);
  });

  it('lists every exact path matchRoute answers outside FIXED_ROUTES', () => {
    expect(rustConst(rust, 'EXACT').sort()).toEqual(exactRoutesIn(router).sort());
  });

  it('fails if either list is empty (the parse did not silently match nothing)', () => {
    expect(fixedRoutesIn(router).length).toBeGreaterThan(20);
    expect(rustConst(rust, 'FIXED').length).toBeGreaterThan(20);
  });
});
