// Run with Node.js and Playwright Chromium installed.
const { chromium } = require('playwright');
const { pathToFileURL } = require('node:url');
const path = require('node:path');

(async () => {
  const browser = await chromium.launch({ headless: true });
  try {
    for (const [width, height] of [[360, 780], [1280, 800]]) {
      const page = await browser.newPage({ viewport: { width, height }, hasTouch: true });
      const errors = [];
      page.on('pageerror', e => errors.push(e.message));
      await page.goto(pathToFileURL(path.resolve(__dirname, '../web/index.html')).href);
      await page.getByText('经典模式', { exact: true }).first().click({ timeout: 5000 });
      await page.waitForFunction(() => !document.querySelector('#home').classList.contains('show'), { timeout: 5000 });
      await page.waitForTimeout(200);
      await page.evaluate(async () => {
        const $ = s => document.querySelector(s);
        const check = (ok, msg) => { if (!ok) throw Error(msg); };
        const frame = () => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
        function pinch(el, wrap) {
          const r = el.getBoundingClientRect();
          const fire = (phase, ...xs) => el.dispatchEvent(new TouchEvent('touch' + phase, {
            bubbles: true, cancelable: true,
            touches: xs.map((dx, i) => new Touch({ identifier: i + 1, target: el,
              clientX: r.x + r.width / 2 + dx, clientY: r.y + r.height / 2 })),
          }));
          const matrix = () => new DOMMatrix(wrap.style.transform);
          fire('start', -10); fire('start', -10, 10); fire('move', -65, 65);
          const before = matrix();
          check(before.a === 5, 'zoom limit');
          fire('end', -65); fire('move', -31);
          check(Math.abs(matrix().e - before.e - 34) < 1, `single-finger pan after pinch (before=${before.e}, after=${matrix().e}, wrap=${wrap.id}, home=${document.querySelector('#home').className})`);
          fire('end');
        }
        const area = $('#game-area');
        const drag = (type, x) => area.dispatchEvent(new TouchEvent(type, {
          bubbles: true, touches: x == null ? [] : [new Touch({
            target: area, identifier: 1, clientX: x, clientY: 110,
          })],
        }));
        for (let i = 0; i < 8; i++) {
          drag('touchstart', 15); drag('touchmove', 325); drag('touchend');
          await new Promise(resolve => requestAnimationFrame(resolve));
        }
        const view = () => new DOMMatrix($('#board-wrapper').style.transform);
        check(view().e > 2000, `free pan outside viewport (got ${view().e})`);
        area.dispatchEvent(new MouseEvent('dblclick', { bubbles: true, clientX: 50, clientY: 150 }));
        check(view().isIdentity, 'offscreen board reset');
        pinch($('#board'), $('#board-wrapper'));
        MineHome.openReplay({ r: 9, c: 9, rp: { v: 1, b: '0'.repeat(81),
          steps: [{ t: 0, a: '开始', c: '', p: -1 }, { t: 30000, a: '翻开', c: '28:1', p: 80 }],
          track: [[0, 4.5, 4.5], [30000, 8.5, 8.5]] } });
        await frame();
        const cv = $('#rp-canvas');
        const pixel = cv.getContext('2d').getImageData(cv.width >> 1, cv.height >> 1, 1, 1).data;
        check(pixel.slice(0, 3).every(v => v > 245), 'white cursor');
        pinch($('.rp-board-scroll'), $('#rp-wrap'));
        $('#rp-reset').click(); await frame();
        check(new DOMMatrix($('#rp-wrap').style.transform).a === 1, 'view reset');
        const hide = value => {
          Object.defineProperty(document, 'hidden', { configurable: true, value });
          document.dispatchEvent(new Event('visibilitychange'));
        };
        const playing = () => $('#rp-play-tx').textContent === '暂停';
        $('#rp-play').click(); await frame(); check(playing(), 'start');
        hide(true); await frame(); check(!playing(), 'pause');
        hide(false); await frame(); check(playing(), 'resume');
        $('#rp-play').click(); hide(true); hide(false); await frame(); check(!playing(), 'stay paused');
      });
      if (errors.length) throw Error(errors.join('\n'));
      console.log(`${width}x${height} OK`);
      await page.close();
    }
  } finally { await browser.close(); }
})().catch(e => { console.error(e.message); process.exitCode = 1; });
