#!/bin/bash
set -e

echo "=== Whisper Tauri - Setup ==="
echo ""

# Check for python3
if ! command -v python3 &> /dev/null; then
    echo "ERROR: python3 is not installed"
    exit 1
fi

VENV_PATH="$HOME/.whisper-env"

if [ -d "$VENV_PATH" ]; then
    echo "Virtual environment already exists at $VENV_PATH"
else
    echo "Creating virtual environment at $VENV_PATH..."
    python3 -m venv "$VENV_PATH"
fi

echo "Installing faster-whisper..."
"$VENV_PATH/bin/pip" install --upgrade pip
"$VENV_PATH/bin/pip" install faster-whisper

echo ""
echo "=== Setup complete ==="
echo "Virtual environment: $VENV_PATH"
echo "The application will automatically use this environment."
