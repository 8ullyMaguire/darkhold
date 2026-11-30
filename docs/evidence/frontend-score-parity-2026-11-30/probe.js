const http = require('http');
const fs = require('fs');
const path = require('path');
const { chromium } = require('/home/alvaro/.hermes/hermes-agent/node_modules/.pnpm/playwright@1.64.0/node_modules/playwright');

const ROOT = '/home/alvaro/.hermes/profiles/coding/cache/scratch/dh-rescore-final';
const PROTO = path.join(ROOT, 'darkhold', 'dist');
const OUT = path.join(ROOT, 'out');
const fsRoot = fs.readdirSync('/home/alvaro/.hermes/profiles/coding/cache/ms-playwright').find(d => d.startsWith('chromium_headless_shell-'));
const BROWSER = `/home/alvaro/.hermes/profiles/coding/cache/ms-playwright/${fsRoot}/chrome-headless-shell-linux64/chrome-headless-shell`;
const ZIP_SHA = '3144352126146812622770ccf883b5de35507691e92109ca8cdb6f4fcf1ca43d';

fs.mkdirSync(OUT, { recursive: true });
const mime = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.png': 'image/png', '.json': 'application/json' };
const server = http.createServer((req, res) => {
  const url = new URL(req.url, 'http://127.0.0.1');
  let file = path.join(PROTO, decodeURIComponent(url.pathname));
  if (!fs.existsSync(file) || fs.statSync(file).isDirectory()) file = path.join(PROTO, 'index.html');
  res.writeHead(200, { 'Content-Type': mime[path.extname(file)] || 'application/octet-stream' });
  fs.createReadStream(file).pipe(res);
});

const PROBE = () => {
  const parse = c => {
    const m = String(c || '').match(/rgba?\(([^)]+)\)/);
    if (!m) return null;
    const p = m[1].split(',').map(Number);
    return { r: p[0], g: p[1], b: p[2], a: p.length > 3 ? p[3] : 1 };
  };
  const blend = (fg, bg) => ({ r: fg.r * fg.a + bg.r * (1 - fg.a), g: fg.g * fg.a + bg.g * (1 - fg.a), b: fg.b * fg.a + bg.b * (1 - fg.a), a: 1 });
  const lum = c => [c.r, c.g, c.b].map(v => { v /= 255; return v <= .03928 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4; }).reduce((s, v, i) => s + v * [.2126, .7152, .0722][i], 0);
  const contrast = (a, b) => { const l1 = lum(a), l2 = lum(b); return (Math.max(l1, l2) + .05) / (Math.min(l1, l2) + .05); };
  const bgOf = el => {
    let node = el, layers = [];
    while (node && node.nodeType === 1) {
      const c = parse(getComputedStyle(node).backgroundColor);
      if (c && c.a > 0) layers.push(c);
      node = node.parentElement;
    }
    let out = { r: 255, g: 255, b: 255, a: 1 };
    for (let i = layers.length - 1; i >= 0; i--) out = blend(layers[i], out);
    return out;
  };
  const text = document.body.innerText || '';
  const contrastFailures = [];
  for (const el of document.querySelectorAll('h1,h2,h3,p,a,button,label,dt,dd,li,span,small,strong')) {
    if (!el.getClientRects().length) continue;
    const own = Array.from(el.childNodes).filter(n => n.nodeType === 3).map(n => n.textContent.trim()).join(' ').trim();
    if (!own) continue;
    const cs = getComputedStyle(el);
    if (cs.visibility === 'hidden' || cs.opacity === '0') continue;
    const fg = parse(cs.color); if (!fg) continue;
    const ratio = contrast(blend(fg, bgOf(el)), bgOf(el));
    if (ratio < 3) contrastFailures.push({ tag: el.tagName, text: own.slice(0, 50), ratio: Math.round(ratio * 100) / 100 });
  }
  const smallTargets = [];
  for (const el of document.querySelectorAll('button,a[href],input[type=button],input[type=submit],select')) {
    if (el.closest('p')) continue;
    if (el.tagName === 'A' && getComputedStyle(el).display === 'inline') continue;
    if (el.dataset.canary !== undefined || el.id === 'dh-canary') continue;
    const r = el.getBoundingClientRect();
    if (r.width < 1 || r.height < 1) continue;
    if (r.width < 44 || r.height < 44) smallTargets.push({ label: (el.innerText || el.getAttribute('aria-label') || '').trim().slice(0, 40), w: Math.round(r.width), h: Math.round(r.height) });
  }
  const darkNav = document.querySelectorAll('nav[aria-label="Darkhold"]');
  return {
    lang: document.documentElement.lang,
    h1Count: document.querySelectorAll('h1').length,
    mainCount: document.querySelectorAll('main').length,
    skipLink: !!document.querySelector('a[href="#main"],a[href="#main-content"]'),
    mainId: document.querySelectorAll('main#main').length,
    darkNavCount: darkNav.length,
    darkNavVisible: Array.from(darkNav).filter(n => n.getClientRects().length > 0).length,
    active: Array.from(document.querySelectorAll('[aria-current="page"]')).map(e => e.textContent.trim().slice(0, 30)),
    overflow: document.documentElement.scrollWidth - document.documentElement.clientWidth,
    contrastFailures,
    smallTargets,
    textMarkers: {
      readableHere: (text.match(/Readable here/g) || []).length,
      referenceOnly: (text.match(/Reference only · text not held/g) || []).length,
      textIsHere: (text.match(/The text is here\./g) || []).length,
      workFacts: (text.match(/Work facts/g) || []).length,
      chooseThis: (text.match(/Choose this if/g) || []).length,
      avoidThis: (text.match(/Avoid this if/g) || []).length,
      notApplied: (text.match(/constraints are not applied by the document search/g) || []).length,
      updatedDay: (text.match(/\bupdated \d{1,2} [A-Z][a-z]{2} \d{4}\b/g) || []).length,
      sourceUnmeasured: (text.match(/source unmeasured/g) || []).length,
      shortlist: (text.match(/Shortlist/g) || []).length,
      shortlistSignedOut: (text.match(/Sign in to keep a shortlist\. Nothing is saved on this device\./g) || []).length,
      backToWork: (text.match(/Back to work/g) || []).length,
      readingControls: document.querySelectorAll('[aria-label="Reading controls"]').length,
      compareFirstFour: (text.match(/Compare the first four results/g) || []).length,
      noVerdict: (text.match(/NO VERDICT/g) || []).length,
      rawWords: (text.match(/\b\d{4,6}\b/g) || []).slice(0, 12),
    },
  };
};

const CANARY = () => {
  const el = document.createElement('span');
  el.id = 'dh-canary';
  el.dataset.canary = '1';
  el.style.cssText = 'display:block;position:fixed;left:0;top:0;z-index:99999;padding:4px;font-size:16px;background:#f4f4f4;color:#ffffff';
  el.textContent = 'Canary';
  document.body.appendChild(el);
};
const REMOVE_CANARY = () => { const e = document.getElementById('dh-canary'); if (e) e.remove(); };

async function sweep(browser, base, label, routes, viewport) {
  const results = [];
  const context = await browser.newContext({ viewport, locale: 'en-US', colorScheme: 'light' });
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', e => errors.push(String(e)));
  for (const [name, route] of Object.entries(routes)) {
    const url = base + route;
    let response = null;
    try {
      response = await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 60000 });
      await page.waitForTimeout(1200);
      const probe = await page.evaluate(PROBE);
      const shot = path.join(OUT, `${label}-${viewport.width}-${name}.png`);
      await page.screenshot({ path: shot, fullPage: false });
      results.push({ name, route, status: response ? response.status() : null, shot, ...probe });
    } catch (e) {
      results.push({ name, route, error: String(e) });
    }
  }
  await page.goto(base + routes.home, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await page.waitForTimeout(600);
  const baseline = (await page.evaluate(PROBE)).contrastFailures.length;
  await page.evaluate(CANARY);
  const injected = await page.evaluate(PROBE);
  const canaryItem = injected.contrastFailures.find(f => f.text === 'Canary');
  await page.evaluate(REMOVE_CANARY);
  const removed = (await page.evaluate(PROBE)).contrastFailures.length;
  const verdict = (injected.contrastFailures.length === baseline + 1 && canaryItem && canaryItem.ratio >= 1.05 && canaryItem.ratio <= 1.15 && removed === baseline) ? 'VALID' : 'INVALID';
  await context.close();
  return { label, viewport: `${viewport.width}x${viewport.height}`, routes: results, canary: { baseline, injected: injected.contrastFailures.length, canaryRatio: canaryItem ? canaryItem.ratio : null, removed, verdict }, errors };
}

(async () => {
  await new Promise(resolve => server.listen(4179, '127.0.0.1', resolve));
  const browser = await chromium.launch({ executablePath: BROWSER, headless: true });
  const baseDeployed = 'https://darkhold.polarisocial.xyz';
  const baseProto = 'http://127.0.0.1:4179';
  const work = '/works/1d8eeae1-cee2-41de-a5ac-d9f6c03741b8';
  const reader = work + '/units/67e51d0a-336b-4468-b1c6-2c3d30648d6e';
  const deployedRoutes = {
    home: '/', search: '/search?q=Planeswalker', zero: '/search?q=zzzznotarealwork',
    work, reader, arena: '/arena', library: '/library', tune: '/tune',
  };
  const protoRoutes = {
    home: '/', find: '/find?q=mapmaker', zero: '/find?q=zzzznotarealwork',
    work: '/work/1', read: '/read/1', keep: '/keep', tune: '/tune', voice: '/voice', operate: '/operate',
  };
  const viewports = [{ width: 1440, height: 1000 }, { width: 390, height: 844 }];
  const out = { date: '2026-11-30', zipSha256: ZIP_SHA, deployedBuild: '0.1.0+652b466b', prototypeBuild: 'index-Dmy4IQmU.js', sweeps: [] };
  for (const vp of viewports) {
    out.sweeps.push(await sweep(browser, baseDeployed, 'deployed', deployedRoutes, vp));
    out.sweeps.push(await sweep(browser, baseProto, 'prototype', protoRoutes, vp));
  }
  await browser.close();
  server.close();
  fs.writeFileSync(path.join(OUT, 'rescore-final.json'), JSON.stringify(out, null, 2));
  console.log(JSON.stringify({ canaries: out.sweeps.map(s => `${s.label} ${s.viewport}: ${s.canary.verdict} ${s.canary.baseline}/${s.canary.injected}/${s.canary.removed} ratio=${s.canary.canaryRatio}`), errors: out.sweeps.map(s => [s.label, s.viewport, s.errors]) }, null, 2));
})().catch(e => { console.error(e); process.exit(1); });
