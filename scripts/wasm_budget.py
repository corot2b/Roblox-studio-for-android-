from pathlib import Path
import gzip
path = Path("dist/pkg/studio_editor_bg.wasm")
data = path.read_bytes()
compressed = len(gzip.compress(data))
print(f"Rust browser WASM: {len(data):,} bytes raw, {compressed:,} bytes gzip")
assert len(data) < 32 * 1024 * 1024, "Raw wasm budget exceeded"
assert compressed < 10 * 1024 * 1024, "Gzip wasm budget exceeded"
