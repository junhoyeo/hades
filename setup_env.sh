#!/bin/bash
# Setup Python virtual environment for hades sync scripts
#
# Usage:
#   ./setup_env.sh
#   source .venv/bin/activate
#
# After activation, you can run:
#   python scripts/sync_krx_data.py --sync
#   python scripts/sync_krx_data.py --symbols 222800

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

echo "Creating Python virtual environment..."
python3 -m venv .venv

echo "Activating virtual environment..."
source .venv/bin/activate

echo "Installing dependencies..."
pip install --upgrade pip
pip install -r requirements.txt

echo ""
echo "✅ Virtual environment ready!"
echo ""
echo "To activate, run:"
echo "  source $SCRIPT_DIR/.venv/bin/activate"
echo ""
echo "Then you can run sync commands:"
echo "  python scripts/sync_krx_data.py --sync"
echo "  python scripts/sync_krx_data.py --symbols 222800"
