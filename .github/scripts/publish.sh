#!/usr/bin/env bash
# Replaces the files of the public "continuous" release with the ones in the given folder.
set -euo pipefail
files="$1"
version="$(jq -r .version "$files/latest.json")"

gh release view continuous > /dev/null 2>&1 || gh release create continuous --prerelease --title "Continuous build" --notes ""

# Builds can end in a different order than they started.
published="$(gh release download continuous --pattern latest.json --output - 2> /dev/null | jq -r .version || true)"
if [[ -n "$published" && "$published" != "$version" && "$(printf '%s\n' "$published" "$version" | sort -V | tail -1)" == "$published" ]]; then
  echo "Version $published is already public: nothing to do."
  exit 0
fi

# latest.json goes last: it announces files that must already be there.
find "$files" -type f ! -name latest.json -exec gh release upload continuous --clobber {} +
gh release upload continuous --clobber "$files/latest.json"

# Files left by older versions of this script.
gh release view continuous --json assets --jq '.assets[].name' | while read -r name; do
  [[ -e "$files/$name" ]] || gh release delete-asset continuous "$name" --yes
done

gh api --silent --method PATCH "repos/$GITHUB_REPOSITORY/git/refs/tags/continuous" -f sha="$GITHUB_SHA" -F force=true
gh release edit continuous --prerelease --title "Toolsy $version" --notes "Automatic build from \`main\`, **replaced on every change**. Installed apps update to it by themselves, after asking.

| | |
|---|---|
| Version | \`$version\` |
| Commit | \`$GITHUB_SHA\` |
| Workflow | [$GITHUB_RUN_ID]($GITHUB_SERVER_URL/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID) |

Updates are signed with the key of the project, but installers are not signed for Apple and Microsoft yet: macOS Gatekeeper and Windows SmartScreen may warn on first open."
