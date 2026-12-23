#!/usr/bin/env node
/**
 * Build a native uni-app APK by updating the compiled app resources inside the
 * official OPAssistant APK shell. This keeps the official DCloud native runtime,
 * package id, icons and native behaviour while shipping the updated JS bundle.
 */
const fs = require('fs')
const path = require('path')
const AdmZip = require('adm-zip')

const [baseApk, appDir, outApk, appId = '__UNI__4982388'] = process.argv.slice(2)
if (!baseApk || !appDir || !outApk) {
  console.error('Usage: node scripts/patch-native-apk.js <base.apk> <app-plus-dir> <out.apk> [appId]')
  process.exit(1)
}

const manifestPath = path.join(appDir, 'manifest.json')
const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'))
manifest.id = appId
if (manifest.plus && manifest.plus.distribute && manifest.plus.distribute.google) {
  manifest.plus.distribute.google.packagename = 'com.openappfilter.opassistant'
  manifest.plus.distribute.google.custompermissions = true
}
fs.writeFileSync(manifestPath, JSON.stringify(manifest))

const zip = new AdmZip(baseApk)
const prefix = `assets/apps/${appId}/www/`

function walk(dir, base = dir) {
  let out = []
  for (const name of fs.readdirSync(dir)) {
    const full = path.join(dir, name)
    const stat = fs.statSync(full)
    if (stat.isDirectory()) out = out.concat(walk(full, base))
    else out.push(path.relative(base, full).split(path.sep).join('/'))
  }
  return out
}

const files = walk(appDir)
for (const rel of files) {
  const entryName = prefix + rel
  if (zip.getEntry(entryName)) zip.deleteFile(entryName)
  zip.addLocalFile(path.join(appDir, rel), path.posix.dirname(entryName), path.posix.basename(entryName))
}
zip.writeZip(outApk)
console.log(`Patched ${files.length} app files into ${outApk} (appId=${appId})`)
