#!/usr/bin/env bash
# Create the three standalone GitHub repositories and push the prepared trees.
#
# The trees are already in .split/:
#   .split/rust-on-rush        history from `git subtree split`
#   .split/python-on-trails    history from `git subtree split`
#   .split/lua-on-moonstone    a fresh repository
#
# Run `gh auth login` first. The script never force-pushes: if a repository
# already has commits, the push is refused and nothing is lost.

set -euo pipefail
cd "$(dirname "$0")"

if ! gh auth status >/dev/null 2>&1; then
  echo "GitHub CLI is not logged in. Run: gh auth login" >&2
  exit 1
fi

owner="floatingskies"

create() {
  local repo="$1" description="$2"
  if gh repo view "$owner/$repo" >/dev/null 2>&1; then
    echo "Repository $owner/$repo already exists; pushing to it."
  else
    gh repo create "$owner/$repo" --public --description "$description"
  fi
}

create rust-on-rush "Rust on Rush: a static site generator built on convention over configuration"
create python-on-trails "Python on Trails: a static site generator built on convention over configuration"
create lua-on-moonstone "Lua on Moonstone: a static site generator built on convention over configuration"

for repo in rust-on-rush python-on-trails lua-on-moonstone; do
  echo "Pushing $repo..."
  git -C ".split/$repo" push -u origin main
done

echo
echo "Done:"
echo "  https://github.com/$owner/rust-on-rush"
echo "  https://github.com/$owner/python-on-trails"
echo "  https://github.com/$owner/lua-on-moonstone"
