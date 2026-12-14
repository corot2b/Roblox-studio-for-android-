"""One-time local credential creation. Prints secrets once; stores only their hashes."""
import hashlib
import json
import os
from pathlib import Path
import secrets
import sys

path = Path("config.local.json")
if path.exists():
    sys.exit("config.local.json already exists; refusing to replace credentials")
origin = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8787"
if not (origin.startswith("https://") or origin == "http://127.0.0.1:8787"):
    sys.exit("Use an HTTPS public origin, or the default localhost origin")
principals = []
secrets_to_print = []
for name, permissions in [("owner",["read","edit","render","approve"]),("agent",["read","edit","render"]),("viewer",["read"])]:
    token = secrets.token_hex(32)
    principals.append({"name":name,"token_sha256":hashlib.sha256(token.encode()).hexdigest(),"projects":["main"],"permissions":permissions})
    secrets_to_print.append((name,token))
config = {"bind":"127.0.0.1:8787","data_dir":str(Path("data").resolve()),"web_dir":str(Path("dist").resolve()),"origins":[origin],"principals":principals}
fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
with os.fdopen(fd,"w") as file:
    json.dump(config,file,indent=2)
print("Save these tokens in your password manager. Never give the owner token to an AI agent.")
for name,token in secrets_to_print:
    print(f"{name}: {token}")
