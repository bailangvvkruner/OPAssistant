import assert from 'node:assert/strict'
import fs from 'node:fs'
import http from 'node:http'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import playwright from 'playwright-core'

const { chromium } = playwright
const __dirname = path.dirname(fileURLToPath(import.meta.url))
const ROOT = path.resolve(__dirname, '..')
const DIST = path.join(ROOT, 'dist', 'build', 'h5')
const OUT_DIR = process.env.E2E_OUT_DIR || path.join(ROOT, 'e2e-artifacts')
const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.svg': 'image/svg+xml',
  '.ttf': 'font/ttf',
  '.woff': 'font/woff',
  '.woff2': 'font/woff2',
  '.ico': 'image/x-icon'
}

function startStaticServer() {
  const server = http.createServer((req, res) => {
    try {
      const urlPath = decodeURIComponent((req.url || '/').split('?')[0])
      let rel = urlPath === '/' ? '/index.html' : urlPath
      const filePath = path.normalize(path.join(DIST, rel))
      if (!filePath.startsWith(DIST)) {
        res.writeHead(403)
        res.end('Forbidden')
        return
      }
      if (fs.existsSync(filePath) && fs.statSync(filePath).isFile()) {
        res.writeHead(200, {
          'Content-Type': MIME[path.extname(filePath).toLowerCase()] || 'application/octet-stream',
          'Cache-Control': 'no-store'
        })
        fs.createReadStream(filePath).pipe(res)
        return
      }
      // Hash router: unknown extension-less paths fall back to index.html.
      if (!path.extname(rel)) {
        const indexPath = path.join(DIST, 'index.html')
        res.writeHead(200, { 'Content-Type': MIME['.html'], 'Cache-Control': 'no-store' })
        fs.createReadStream(indexPath).pipe(res)
        return
      }
      res.writeHead(404)
      res.end('Not found')
    } catch (err) {
      res.writeHead(500)
      res.end(String(err))
    }
  })
  return new Promise((resolve) => {
    server.listen(0, '127.0.0.1', () => resolve({ server, port: server.address().port }))
  })
}

async function launchBrowser() {
  if (process.env.E2E_CDP_URL) {
    const browser = await chromium.connectOverCDP(process.env.E2E_CDP_URL, { timeout: 10000 })
    return { browser, owned: false }
  }
  const launchOptions = { headless: true }
  if (process.env.E2E_CHROME_PATH) {
    launchOptions.executablePath = process.env.E2E_CHROME_PATH
    const browser = await chromium.launch(launchOptions)
    return { browser, owned: true }
  }
  const channel = process.env.E2E_CHANNEL || 'chrome'
  try {
    const browser = await chromium.launch({ ...launchOptions, channel })
    return { browser, owned: true }
  } catch (err) {
    console.log(`[e2e] Chrome channel '${channel}' unavailable, trying bundled Chromium: ${String(err.message).split('\n')[0]}`)
    const browser = await chromium.launch(launchOptions)
    return { browser, owned: true }
  }
}

async function main() {
  assert.ok(fs.existsSync(path.join(DIST, 'index.html')), 'dist/build/h5 is missing; run build:h5 and prepare-web-assets first')
  fs.mkdirSync(OUT_DIR, { recursive: true })

  const { server, port } = await startStaticServer()
  const baseUrl = `http://127.0.0.1:${port}`
  const { browser, owned } = await launchBrowser()
  let context
  let createdContext = false
  if (owned) {
    context = await browser.newContext({
      viewport: { width: 390, height: 844 },
      deviceScaleFactor: 2,
      isMobile: true,
      hasTouch: true,
      locale: 'en-US'
    })
    createdContext = true
  } else {
    // Connected over CDP: prefer a fresh incognito-like context.
    try {
      context = await browser.newContext({
        viewport: { width: 390, height: 844 },
        deviceScaleFactor: 2,
        isMobile: true,
        hasTouch: true,
        locale: 'en-US'
      })
      createdContext = true
    } catch (err) {
      context = browser.contexts()[0]
      console.log('[e2e] falling back to existing browser context:', err.message)
    }
  }
  await context.addInitScript({ path: path.join(__dirname, 'mock-bridge.js') })
  await context.addInitScript(() => {
    try {
      localStorage.clear()
      sessionStorage.clear()
    } catch (e) {}
  })
  const page = await context.newPage()

  const consoleErrors = []
  page.on('pageerror', (err) => consoleErrors.push('pageerror: ' + err.message))
  page.on('console', (msg) => {
    if (msg.type() === 'error') {
      const loc = msg.location();
      consoleErrors.push('console: ' + msg.text() + ' @ ' + (loc.url || 'unknown'))
    }
  })
  page.on('requestfailed', (req) => console.log('[e2e] requestfailed:', req.url(), req.failure() && req.failure().errorText))
  page.on('response', (res) => { if (res.status() >= 400) console.log('[e2e] http-error:', res.status(), res.url()) })

  async function shot(name) {
    const file = path.join(OUT_DIR, name)
    await page.screenshot({ path: file })
    return file
  }

  async function metrics(label) {
    const info = await page.evaluate(() => ({
      url: location.href,
      viewport: window.innerWidth + 'x' + window.innerHeight,
      scrollWidth: document.documentElement.scrollWidth,
      bodyHeight: document.body.getBoundingClientRect().height,
      text: document.body.innerText.replace(/\s+/g, ' ').slice(0, 160)
    }))
    console.log(`[e2e] ${label}:`,
      `url=${info.url}`,
      `viewport=${info.viewport}`,
      `scrollWidth=${info.scrollWidth}`,
      `bodyHeight=${info.bodyHeight}`)
    if (info.scrollWidth > 392) console.log(`[e2e] WARN horizontal overflow on ${label}: ${info.scrollWidth}px`)
    return info
  }

  // App icons are fetched directly by <image> from the router in the real app;
  // serve a tiny PNG for the fake IPv6 router used in this test.
  const TINY_PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64')
  await context.route('**/luci-static/resources/app_icons/**', (route) => route.fulfill({ status: 200, contentType: 'image/png', body: TINY_PNG }))

  const wait = (ms) => page.waitForTimeout(ms)

  try {
    // 1. Device list (empty state)
    await page.goto(baseUrl + '/index.html', { waitUntil: 'load' })
    await page.waitForFunction(() => document.body.innerText.includes('Devices'), null, { timeout: 10000 })
    await wait(500)
    let info = await metrics('device-list-empty')
    assert.match(info.text, /No devices yet/)
    assert.equal(await page.evaluate(() => getComputedStyle(document.body).margin), '0px')
    await shot('01-device-list-empty.png')

    // 2. Top menu popup
    await page.locator('.menu-btn').click()
    await wait(600)
    assert.match(await page.locator('body').innerText(), /Help/)
    assert.match(await page.locator('body').innerText(), /Language Settings/)
    assert.match(await page.locator('body').innerText(), /About/)
    await metrics('device-list-menu')
    await shot('02-device-list-menu.png')
    // Close menu via mask click.
    const mask = page.locator('.uni-popup__mask:visible').first()
    if (await mask.count()) await mask.click({ position: { x: 10, y: 400 } })
    else await page.keyboard.press('Escape')
    await wait(500)

    // 3. Add device popup and IPv6 host preservation
    await page.locator('.add-btn').click()
    await page.waitForSelector('.popup-content', { state: 'visible', timeout: 5000 })
    await wait(400)
    assert.match(await page.locator('.popup-content').innerText(), /Add Device/)
    const popupBox = await page.locator('.popup-content').boundingBox()
    assert.ok(popupBox && popupBox.y >= 0 && popupBox.y + popupBox.height <= 844,
      'Add Device popup should fit within 390x844 viewport: ' + JSON.stringify(popupBox))
    const inputs = page.locator('.popup-content input')
    await inputs.nth(0).fill('2409:8a55:1:2::1')
    await inputs.nth(1).fill('root')
    await inputs.nth(2).fill('secretpass')
    await inputs.nth(3).fill('80')
    await inputs.nth(4).fill('OpenWrt IPv6')
    await metrics('add-device-popup')
    await shot('03-add-device.png')
    await page.locator('.confirm-btn').click()
    await page.waitForFunction(() => document.body.innerText.includes('2409:8a55:1:2::1'), null, { timeout: 5000 })
    await wait(600)
    await wait(500)
    await metrics('device-list-with-device')
    await shot('04-device-list-device.png')

    // 4. Connect to the device -> mocked OpenWrt home
    await page.locator('.device-card').click()
    await page.waitForFunction(() => document.body.innerText.includes('OpenWrt One'), null, { timeout: 10000 })
    await wait(1200)
    info = await metrics('openwrt-home')
    assert.match(info.text, /OpenWrt One/)
    assert.equal(await page.evaluate(() => document.querySelectorAll('.uni-tabbar__item').length), 5)
    await shot('05-openwrt-home.png')

    const requestCalls = await page.evaluate(() => window.__E2E__.calls.filter((c) => c.command === 'http_request').map((c) => c.args))
    const ubusCalls = requestCalls.filter((c) => c.url.includes('/ubus'))
    assert.ok(ubusCalls.length > 0, 'home should have made ubus requests')
    assert.ok(ubusCalls.some((c) => c.url === 'http://[2409:8a55:1:2::1]:80/ubus'),
      'IPv6 host must be bracketed in router URL; got ' + [...new Set(ubusCalls.map((c) => c.url))].join(', '))

    const tabItems = page.locator('.uni-tabbar__item')
    console.log('[e2e] tabbar text:', (await page.locator('.uni-tabbar').innerText()).replace(/\s+/g, ' '))

    // 5. Statistics tab (bandwidth + load chart)
    await tabItems.nth(1).click()
    await page.waitForFunction(() => document.body.innerText.includes('br-lan'), null, { timeout: 10000 })
    await wait(1000)
    info = await metrics('statistics-bandwidth')
    assert.match(info.text, /br-lan/)
    assert.ok((await page.locator('canvas').count()) > 0, 'statistics bandwidth should render an echart canvas')
    await shot('06-statistics-bandwidth.png')
    const statTabs = page.locator('.page_tab_item')
    if ((await statTabs.count()) >= 2) {
      await statTabs.nth(1).click()
      await wait(1200)
      await metrics('statistics-load')
      await shot('07-statistics-load.png')
    }

    // 6. Client tab: user list (when appfilter is present) + wireless list
    await tabItems.nth(2).click()
    await page.waitForFunction(() => document.body.innerText.includes('Alice') || document.body.innerText.includes('Wireless Clients'), null, { timeout: 10000 })
    await wait(1200)
    info = await metrics('client')
    assert.match(info.text, /Alice|Wireless Clients/)
    await shot('08-client-user-list.png')
    const clientTabs = page.locator('.page_tab_item')
    console.log('[e2e] client tabs:', (await clientTabs.allInnerTexts()).join(' | '))
    const wirelessTab = clientTabs.filter({ hasText: /Wireless/i }).first()
    if (await wirelessTab.count()) {
      await wirelessTab.click()
      await page.waitForFunction(() => document.body.innerText.includes('iPhone'), null, { timeout: 10000 })
      await wait(1000)
      info = await metrics('client-wireless')
      assert.match(info.text, /iPhone/)
      await shot('09-client-wireless.png')
    }
    const userListTab = clientTabs.filter({ hasText: /User List/i }).first()
    if (await userListTab.count()) {
      await userListTab.click()
      await wait(800)
      await metrics('client-user-list-again')
    }

    // 7. Network tab
    await tabItems.nth(3).click()
    await page.waitForFunction(() => document.body.innerText.includes('192.168.1.1') || document.body.innerText.includes('wan'), null, { timeout: 10000 })
    await wait(1000)
    info = await metrics('network')
    assert.match(info.text, /WAN|192\.168\.1\.1/)
    await shot('10-network.png')
    const netTabs = page.locator('.page_tab_item')
    if ((await netTabs.count()) >= 3) {
      await netTabs.nth(1).click()
      await wait(800)
      info = await metrics('network-devices')
      assert.match(info.text, /Ethernet|Bridge/)
      assert.match(info.text, /117\.7 MB/)
      await shot('11-network-devices.png')
      await netTabs.nth(2).click()
      await wait(800)
      await metrics('network-wireless')
      await shot('12-network-wireless.png')
    }

    // 8. Apps tab (static plugin grid)
    await tabItems.nth(4).click()
    await wait(1000)
    info = await metrics('apps')
    assert.match(info.text, /App Center|Parental Control/)
    await shot('13-apps.png')

    // 9. Single-device login page
    await page.goto(baseUrl + '/index.html#/pages/single/login', { waitUntil: 'load' })
    await page.waitForFunction(() => document.body.innerText.includes('OPAssistant'), null, { timeout: 10000 })
    await wait(800)
    info = await metrics('single-login')
    assert.match(info.text, /Username/)
    await shot('14-single-login.png')

    if (consoleErrors.length) {
      throw new Error('Browser console errors:\n' + consoleErrors.join('\n'))
    }
    console.log(`[e2e] PASS — screenshots written to ${OUT_DIR}`)
  } finally {
    await page.close().catch(() => {})
    if (createdContext) await context.close().catch(() => {})
    await browser.close().catch(() => {})
    server.close()
    if (typeof server.closeAllConnections === 'function') server.closeAllConnections()
  }
}

main().catch((err) => {
  console.error('[e2e] FAIL:', err && err.stack || err)
  process.exit(1)
})
