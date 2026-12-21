// Every build gets its own number, or installed apps would not see it as an update:
// major and minor come from tauri.conf.json, the patch is the number of the workflow run.
import { readFileSync, writeFileSync } from 'node:fs'

const run = process.env.GITHUB_RUN_NUMBER
if (!/^\d+$/.test(run ?? '')) throw new Error('GITHUB_RUN_NUMBER is missing')

const { version } = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8'))
const [major, minor] = version.split('.')
const release = { version: `${major}.${minor}.${run}`, bundle: { createUpdaterArtifacts: true } }
writeFileSync('src-tauri/release.conf.json', JSON.stringify(release, null, 2))
console.log(release.version)
