// Collects the installers built on every system, under names that do not change between
// versions, and writes the latest.json file read by the updater of the app.
// Usage: node release-files.mjs <artifacts folder> <output folder>
import { cpSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const [artifacts, output] = process.argv.slice(2)
const downloads = `https://github.com/${process.env.GITHUB_REPOSITORY}/releases/download/continuous`

// The updater replaces the app with the same kind of package it was installed from.
const FILES = [
  { pattern: /_aarch64\.dmg$/, name: 'Toolsy-macOS-arm64.dmg' },
  { pattern: /\.app\.tar\.gz$/, name: 'Toolsy-macOS-arm64.app.tar.gz', platforms: ['darwin-aarch64'] },
  { pattern: /_x64-setup\.exe$/, name: 'Toolsy-Windows-x64-setup.exe', platforms: ['windows-x86_64-nsis', 'windows-x86_64'] },
  { pattern: /_x64_[\w-]+\.msi$/, name: 'Toolsy-Windows-x64.msi', platforms: ['windows-x86_64-msi'] },
  { pattern: /_amd64\.AppImage$/, name: 'Toolsy-Linux-x64.AppImage', platforms: ['linux-x86_64-appimage', 'linux-x86_64'] },
  { pattern: /_amd64\.deb$/, name: 'Toolsy-Linux-x64.deb', platforms: ['linux-x86_64-deb'] },
  { pattern: /\.x86_64\.rpm$/, name: 'Toolsy-Linux-x64.rpm', platforms: ['linux-x86_64-rpm'] },
]

const built = readdirSync(artifacts, { recursive: true }).map(String)
const versions = new Set()
const platforms = {}
mkdirSync(output, { recursive: true })

for (const { pattern, name, platforms: keys = [] } of FILES) {
  const found = built.filter((path) => pattern.test(path))
  if (found.length !== 1) throw new Error(`Expected one file for ${name}, found: ${found.join(', ') || 'none'}`)
  const source = join(artifacts, found[0])
  cpSync(source, join(output, name))
  if (keys.length === 0) continue

  const signature = readFileSync(`${source}.sig`, 'utf8').trim()
  // The app refuses updates whose signature does not name their version.
  const version = /\bversion:(\S+)/.exec(Buffer.from(signature, 'base64').toString())?.[1]
  if (!version) throw new Error(`The signature of ${name} has no version`)
  versions.add(version)
  for (const key of keys) platforms[key] = { url: `${downloads}/${name}`, signature }
}

if (versions.size !== 1) throw new Error(`Files of different versions: ${[...versions].join(', ')}`)
const [version] = versions
writeFileSync(join(output, 'latest.json'), JSON.stringify({ version, pub_date: new Date().toISOString(), platforms }, null, 2))
console.log(`Toolsy ${version}: ${readdirSync(output).join(', ')}`)
