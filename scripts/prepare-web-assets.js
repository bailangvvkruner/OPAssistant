#!/usr/bin/env node
const fs = require('fs')
const path = require('path')

const root = path.resolve(__dirname, '..')
const dist = path.join(root, 'dist', 'build', 'h5')

if (!fs.existsSync(path.join(dist, 'index.html'))) {
  console.error('H5 build not found at dist/build/h5. Run npm run build:h5 first.')
  process.exit(1)
}

fs.copyFileSync(path.join(root, 'scripts', 'native-bridge.js'), path.join(dist, 'native-bridge.js'))

const indexPath = path.join(dist, 'index.html')
let html = fs.readFileSync(indexPath, 'utf8')
if (!html.includes('/static/index.css')) {
  html = html.replace(/<head[^>]*>/i, (match) => match + '<link rel="stylesheet" href="/static/index.css">')
}
if (!html.includes('/native-bridge.js')) {
  if (/<head[^>]*>/i.test(html)) {
    html = html.replace(/<head[^>]*>/i, (match) => match + '<script src="/native-bridge.js"></script>')
  } else {
    html = '<script src="/native-bridge.js"></script>' + html
  }
  fs.writeFileSync(indexPath, html)
}

console.log('Prepared Tauri web assets in', dist)
