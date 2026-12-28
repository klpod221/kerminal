#!/bin/bash
# ------------------------------------------
# Shared script to update version and recreate tag to trigger GitHub Actions release
# Supports both stable (vX.Y.Z) and prerelease (vX.Y.Z-beta.1) tags.
# Written by klpod221 - github.com/klpod221
# ------------------------------------------

set -euo pipefail

SEPARATOR="=========================================="

if [[ $# -ne 1 || -z "${1:-}" ]]; then
    echo "Usage: $0 <tag-name>"
    echo "Example: $0 v0.2.0"
    echo "Example: $0 v0.2.0-beta.1"
    exit 1
fi

TAG="$1"

# Auto-detect app/repo name from git remote (falls back to current directory name)
REMOTE_URL="$(git remote get-url origin 2>/dev/null || true)"
if [[ -n "$REMOTE_URL" ]]; then
    APP_NAME="$(basename -s .git "$REMOTE_URL")"
else
    APP_NAME="$(basename "$PWD")"
fi

# Validate tag format (semver with optional prerelease suffix)
if [[ ! "$TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
    echo "⚠️  Warning: Tag should follow format vX.Y.Z or vX.Y.Z-prerelease (e.g., v0.2.0, v0.2.0-beta.1)"
    read -p "Continue anyway? (y/n): " CONTINUE
    if [[ "$CONTINUE" != "y" ]]; then
        exit 0
    fi
fi

echo "$SEPARATOR"
echo "  [$APP_NAME] Update Version to match Tag: $TAG"
echo "$SEPARATOR"
echo ""

VERSION="${TAG:1}"  # Remove the 'v' prefix
echo "🔄 Updating version to $VERSION in workspace Cargo.toml..."
sed -i.bak -E "s/^version = \"[^\"]+\"/version = \"$VERSION\"/" Cargo.toml
rm -f Cargo.toml.bak

FILES_TO_ADD=("Cargo.toml" "Cargo.lock")

if [[ "$VERSION" != *-* ]]; then
    for pkg in "packaging/aur/${APP_NAME}/PKGBUILD" "packaging/aur/${APP_NAME}-bin/PKGBUILD"; do
        if [[ -f "$pkg" ]]; then
            echo "🔄 Updating $pkg to $VERSION..."
            sed -i.bak -E "s/^pkgver=.*/pkgver=$VERSION/; s/^pkgrel=.*/pkgrel=1/" "$pkg"
            rm -f "${pkg}.bak"
            FILES_TO_ADD+=("$pkg")
        fi
    done
else
    echo "ℹ️  Prerelease detected ($VERSION); skipping AUR PKGBUILD version bump."
fi

cargo check --workspace

echo "$SEPARATOR"
echo "  Committing Version Update"
echo "$SEPARATOR"
echo ""

git add "${FILES_TO_ADD[@]}"

if git diff --cached --quiet && git diff --quiet; then
    echo "ℹ️  No changes to commit. Skipping commit and push."
else
    echo "📝 Committing changes..."
    git commit -m "chore: update version to $VERSION"
    echo "📤 Pushing to origin main..."
    git push origin main > /dev/null
    echo "✅ Changes committed and pushed successfully."
fi

echo "$SEPARATOR"
echo "  Recreating Git Tag: $TAG"
echo "$SEPARATOR"
echo ""

if git rev-parse "$TAG" >/dev/null 2>&1; then
    echo "🗑️  Deleting local tag: $TAG"
    git tag -d "$TAG"
else
    echo "ℹ️  Local tag doesn't exist"
fi

if git ls-remote --tags origin | grep -q "refs/tags/$TAG"; then
    echo "🗑️  Deleting remote tag: $TAG"
    git push origin ":refs/tags/$TAG"
else
    echo "ℹ️  Remote tag doesn't exist"
fi

echo ""
echo "✨ Creating new tag: $TAG"
git tag -f "$TAG"

echo "📤 Pushing tag to remote..."
git push origin "$TAG" --force

echo ""
echo "✅ Done! Version updated and tag recreated."
echo ""
echo "🚀 GitHub Actions workflow should start running soon."
echo ""
echo "View the workflow at:"
echo "https://github.com/klpod221/${APP_NAME}/actions"
