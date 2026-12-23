#!/usr/bin/env node
const fs = require('fs')
const path = require('path')

const root = path.resolve(__dirname, '..')
const androidDir = path.join(root, 'src-tauri', 'gen', 'android')
const gradleFile = path.join(androidDir, 'app', 'build.gradle.kts')
const keystorePath = process.env.OPASSISTANT_KEYSTORE || path.join(root, 'debug.keystore')

if (!fs.existsSync(gradleFile)) {
  console.error('Generated Gradle file not found:', gradleFile)
  process.exit(1)
}

fs.writeFileSync(
  path.join(androidDir, 'keystore.properties'),
  `keyAlias=androiddebugkey\npassword=android\nstoreFile=${keystorePath}\n`
)

let s = fs.readFileSync(gradleFile, 'utf8')
s = s.replace('manifestPlaceholders["usesCleartextTraffic"] = "false"', 'manifestPlaceholders["usesCleartextTraffic"] = "true"')
let imports = ''
if (!s.includes('import java.io.FileInputStream')) imports += 'import java.io.FileInputStream\n'
if (!s.includes('import java.util.Properties')) imports += 'import java.util.Properties\n'
s = imports + s

if (!s.includes('signingConfigs {')) {
  const signing = `signingConfigs {
    create("release") {
        val keystorePropertiesFile = rootProject.file("keystore.properties")
        val keystoreProperties = Properties()
        if (keystorePropertiesFile.exists()) {
            keystoreProperties.load(FileInputStream(keystorePropertiesFile))
        }
        keyAlias = keystoreProperties["keyAlias"] as String
        keyPassword = keystoreProperties["password"] as String
        storeFile = file(keystoreProperties["storeFile"] as String)
        storePassword = keystoreProperties["password"] as String
    }
}
`
  const idx = s.indexOf('buildTypes')
  if (idx < 0) {
    console.error('buildTypes block not found in', gradleFile)
    process.exit(1)
  }
  s = s.slice(0, idx) + signing + s.slice(idx)
}

if (!s.includes('signingConfigs.getByName("release")')) {
  s = s.replace(
    /(getByName\("release"\)\s*\{)/,
    '$1\n            signingConfig = signingConfigs.getByName("release")'
  )
}

fs.writeFileSync(gradleFile, s)
console.log('Configured release signing for Tauri Android project')
