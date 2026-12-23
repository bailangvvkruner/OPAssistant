#!/usr/bin/env node
const fs = require('fs')
const path = require('path')

const root = path.resolve(__dirname, '..')
const src = path.join(root, 'dist', 'build', 'h5')
const dest = path.join(root, 'native-android', 'app', 'src', 'main', 'assets', 'www')

if (!fs.existsSync(path.join(src, 'index.html'))) {
  console.error('H5 build not found at dist/build/h5. Run npm run build:h5 first.')
  process.exit(1)
}

fs.rmSync(dest, { recursive: true, force: true })
fs.mkdirSync(dest, { recursive: true })
fs.cpSync(src, dest, { recursive: true })
fs.copyFileSync(path.join(root, 'scripts', 'native-bridge.js'), path.join(dest, 'native-bridge.js'))

const indexPath = path.join(dest, 'index.html')
let html = fs.readFileSync(indexPath, 'utf8')
if (!html.includes('/native-bridge.js')) {
  if (/<head[^>]*>/i.test(html)) {
    html = html.replace(/<head[^>]*>/i, (match) => match + '<script src="/native-bridge.js"></script>')
  } else {
    html = '<script src="/native-bridge.js"></script>' + html
  }
  fs.writeFileSync(indexPath, html)
}

console.log('Prepared native WebView assets in', dest)
