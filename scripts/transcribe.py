import sys

import whisper

if len(sys.argv) < 3:
    print("Usage: transcribe.py <model_size> <audio_path> [language]", file=sys.stderr)
    sys.exit(1)

model_size = sys.argv[1]
audio_path = sys.argv[2]
language = sys.argv[3] if len(sys.argv) > 3 and sys.argv[3] != "auto" else None

model = whisper.load_model(model_size)
result = model.transcribe(audio_path, language=language)

print(result["text"].strip(), end="")
