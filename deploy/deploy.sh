#!/usr/bin/env bash
# Builds on a Mac for a Linux server (x86_64 Debian 13) and ships it there.
# Needs: brew install zig && cargo install cargo-zigbuild && rustup target add x86_64-unknown-linux-gnu
# Usage: DEPLOY_HOST=user@server deploy/deploy.sh
set -euo pipefail

: "${DEPLOY_HOST:?Set DEPLOY_HOST to the ssh target of the server, e.g. DEPLOY_HOST=me@homelab}"
DEPLOY_PATH="${DEPLOY_PATH:-/home/lists/lists}"
TARGET=x86_64-unknown-linux-gnu

cd "$(dirname "$0")/.."

cargo zigbuild --release --target "$TARGET.2.31"
npm run build

ssh "$DEPLOY_HOST" "mkdir -p $DEPLOY_PATH/resources/views $DEPLOY_PATH/storage/app $DEPLOY_PATH/storage/logs"
# A running dev server leaves public/hot behind, which would point production's pages at it.
rsync -az --delete --exclude=/hot --delete-excluded public/ "$DEPLOY_HOST:$DEPLOY_PATH/public/"
rsync -az --delete resources/views/ "$DEPLOY_HOST:$DEPLOY_PATH/resources/views/"
rsync -az "target/$TARGET/release/shopping-lists" "$DEPLOY_HOST:$DEPLOY_PATH/shopping-lists.new"

# Migrations are built into the binary, so the new one runs them before the server restarts on it.
ssh -t "$DEPLOY_HOST" "cd $DEPLOY_PATH && mv shopping-lists.new shopping-lists && ./shopping-lists migrate --force && sudo systemctl restart lists"
