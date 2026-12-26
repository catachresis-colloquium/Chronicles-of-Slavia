// SPDX-License-Identifier: AGPL-3.0-or-later
// Independent, offline observations of the private v1.5 browser build.
'use strict';

const fs = require('node:fs');
const { pathToFileURL } = require('node:url');

const header = 'case|step|anya|donna|knows_following|retained_noise|visited_hive|heard_about_hive';
const positions = { distant: 1450, earshot: 1720, nearby: 2035 };

async function observe(browser, url, name, x, rows) {
  // Only the resume step reuses storage. Never open a user's browser profile.
  const page = await browser.newPage({
    viewport: { width: 1440, height: 810 }, deviceScaleFactor: 0.74, offline: true,
  });
  const errors = [];
  page.setDefaultTimeout(10000);
  page.on('pageerror', error => errors.push(error.message));
  page.on('console', msg => { if (msg.type() === 'error') errors.push(msg.text()); });
  page.on('request', req => { if (/^https?:/.test(req.url())) errors.push('Network request'); });

  const key = k => page.keyboard.press(k);
  const click = selector => page.locator(selector).first().click();
  const step = n => page.evaluate(count => {
    if (taleScene) return theatre(count / 60);
    for (let i = 0; i < count && !modal && !chapterOpen; i++) tick(1 / 60);
    if (!chapterOpen) draw();
  }, n);

  async function record(stage) {
    const cells = await page.evaluate(() => {
      const d = recollect.last('d', 'greet');
      return [
        recollect.last('a', 'greet')?.how || 'none', d?.how || 'none',
        Number(recollect.knows('d', 'greet')), Number(!!d?.before || d?.how === 'heard'),
        Number(!!(s.route15.d & 8)), Number(!!(s.route15.reported.d & 8)),
      ];
    });
    rows.push([name, stage, ...cells].join('|'));
  }

  try {
    // Advance simulation explicitly, leaving the browser's UI frames intact.
    await page.addInitScript(() => {
      const request = window.requestAnimationFrame.bind(window);
      window.requestAnimationFrame = fn => ['loop', 'frame'].includes(fn.name) ? 0 : request(fn);
    });
    await page.goto(url);
    await page.evaluate(() => draw());
    await click('#begin');
    await click('#skip');
    await step(35);
    await page.evaluate(donnaX => {
      s.hare = 3;
      s.cloth = 'torn';
      s.q.met = true;
      s.who = 'anya';
      s.anya.x = 2100;
      s.donna.x = donnaX;
      s.donna.dir = 1;
      cam = 1470;
      draw();
    }, x);

    await key('e');
    await step(8);
    await record('action');
    await key('i');
    await click('[data-mode="d"]');
    await click('[data-mode="both"]');
    await key('Escape');
    await record('inspect');

    if (name !== 'nearby') {
      await page.evaluate(() => { s.anya.x = 1820; s.donna.x = 1680; draw(); });
      await step(2);
      await record('rejoin');
      await click('#think15');
      await click('#tell15');
      await key('Escape');
      await record('tell');
      await page.reload();
      await page.evaluate(() => draw());
      await click('#begin');
      await step(3);
      await record('resume');
    }
  } finally {
    await page.close();
  }
  if (errors.length) throw new Error(name + ': ' + errors.join('\n'));
}

async function main() {
  const [source, output] = process.argv.slice(2);
  if (!source || !output || process.argv.length !== 4) {
    throw new Error('Usage: node capture.cjs INPUT.html NEW_OUTPUT.psv');
  }
  if (!fs.statSync(source).isFile()) throw new Error('Expected a regular input file');
  if (fs.existsSync(output)) throw new Error('Output already exists');
  const { chromium } = require(process.env.SLAVIA_PLAYWRIGHT || 'playwright-core');
  const browser = await chromium.launch({
    channel: process.env.SLAVIA_BROWSER_CHANNEL || 'msedge', headless: true, args: ['--disable-gpu'],
  });
  const rows = [header];
  try {
    for (const [name, x] of Object.entries(positions)) {
      await observe(browser, pathToFileURL(source).href, name, x, rows);
    }
  } finally {
    await browser.close();
  }
  fs.writeFileSync(output, rows.join('\n') + '\n', { flag: 'wx' });
  console.log('Captured ' + (rows.length - 1) + ' observations');
}

main().catch(error => { console.error(error.message); process.exitCode = 1; });
