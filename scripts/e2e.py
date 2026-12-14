"""Exercise the actual HTTP server, frame child process, checkpoints and FFmpeg."""
import hashlib
import json
import math
import os
from pathlib import Path
import secrets
import signal
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request

binary = str(Path(sys.argv[1]).resolve())
artifacts = Path("artifacts")
artifacts.mkdir(exist_ok=True)
with tempfile.TemporaryDirectory(prefix="studio-e2e-") as directory:
    root = Path(directory)
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    token, owner_token = secrets.token_hex(32), secrets.token_hex(32)
    config = {"bind": f"127.0.0.1:{port}", "data_dir": str(root / "data"), "web_dir": str(root / "web"), "origins": [], "principals": [
        {"name": "agent", "token_sha256": hashlib.sha256(token.encode()).hexdigest(), "projects": ["main"], "permissions": ["read", "edit", "render"]},
        {"name": "owner", "token_sha256": hashlib.sha256(owner_token.encode()).hexdigest(), "projects": ["main"], "permissions": ["read", "edit", "render", "approve"]}
    ]}
    config_path = root / "config.json"
    config_path.write_text(json.dumps(config))
    base = f"http://127.0.0.1:{port}"
    log = (artifacts / "server.log").open("w")

    def start():
        process = subprocess.Popen([binary, str(config_path)], stdout=log, stderr=log, start_new_session=True)
        deadline = time.monotonic() + 10
        while time.monotonic() < deadline:
            if process.poll() is not None:
                raise AssertionError("server exited during startup")
            try:
                urllib.request.urlopen(base + "/health", timeout=1).close()
                return process
            except OSError:
                time.sleep(0.05)
        process.kill()
        raise AssertionError("server startup timed out")

    def rpc(method, params=None, key=token):
        payload = {"jsonrpc": "2.0", "id": 1, "method": method, "params": params or {}}
        req = urllib.request.Request(base + "/mcp", json.dumps(payload).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + key})
        with urllib.request.urlopen(req, timeout=10) as response:
            return json.load(response)

    def call(tool_name, **args):
        result = rpc("tools/call", {"name": tool_name, "arguments": {"project_id": "main", **args}})["result"]
        assert not result["isError"], result
        return json.loads(result["content"][0]["text"])

    revision = 0
    def edit(tool_name, **args):
        global revision
        result = call(tool_name, expected_revision=revision, **args)
        revision = result["revision"]
        return result

    process = start()
    try:
        init = rpc("initialize", {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "e2e", "version": "1"}})
        assert init["result"]["protocolVersion"] == "2025-03-26"
        tools = rpc("tools/list")["result"]["tools"]
        assert all(t["inputSchema"]["additionalProperties"] is False for t in tools)
        root_id = edit("create_character_rig", name="Lead", position=[0,0,0], color=[0.2,0.45,0.7])["object_id"]
        edit("generate_environment", count=4, seed=77)
        edit("create_object", name="Ground", geometry={"kind":"cube"}, transform={"position":[0,-0.25,0],"scale":[40,0.5,40]})
        edit("animate_character", object_id=root_id, seconds=2, distance=3)
        eye, target = [12,7,3], [0,1.6,-1.5]
        direction = [b-a for a,b in zip(eye,target)]
        length = math.sqrt(sum(v*v for v in direction))
        direction = [v/length for v in direction]
        yaw, pitch = math.atan2(-direction[0],-direction[2]), math.asin(direction[1])
        sx,cx,sy,cy = math.sin(pitch/2),math.cos(pitch/2),math.sin(yaw/2),math.cos(yaw/2)
        rotation = [sx*cy,cx*sy,-sx*sy,cx*cy]
        camera = edit("create_object", name="Camera", geometry={"kind":"camera","orthographic":False,"fov":50}, transform={"position":eye,"rotation":rotation})["object_id"]
        edit("set_active_camera", object_id=camera)
        scene = call("inspect_scene")
        assert len(scene["objects"]) == 13 and len(scene["tracks"]) == 5
        unknown = rpc("tools/call", {"name":"generate_video_from_prompt", "arguments":{"project_id":"main"}})
        assert unknown["result"]["isError"] is True
        # Permission cannot be self-approved by an agent.
        disposable = edit("create_object", name="Disposable", geometry={"kind":"cube"})["object_id"]
        approval = call("request_delete_object", object_id=disposable)["approval"]["id"]
        request = urllib.request.Request(base + "/api/approvals/" + approval, b"", {"Authorization":"Bearer " + owner_token})
        urllib.request.urlopen(request, timeout=5).close()
        edit("delete_object", object_id=disposable, approval_id=approval)
        job = call("render_animation", settings={"width":320,"height":180,"fps":24,"start_frame":0,"end_frame":119})["job"]["id"]
        deadline = time.monotonic() + 90
        while time.monotonic() < deadline:
            status = call("get_render_progress", job_id=job)["job"]
            assert status["status"] != "failed", status
            if status["completed"] >= 3:
                break
            time.sleep(0.15)
        else:
            raise AssertionError("no rendered frame within deadline")
        paused = call("pause_render", job_id=job)["job"]
        assert paused["status"] == "paused"
        first = root / "data" / "jobs" / job / "frame-000000.png"
        first_hash = hashlib.sha256(first.read_bytes()).hexdigest()
        # Simulate loss of the coordinator process after an acknowledged checkpoint.
        os.killpg(process.pid, signal.SIGKILL)
        process.wait(timeout=5)
        process = start()
        assert call("get_render_progress", job_id=job)["job"]["status"] == "paused"
        # A corrupted cached frame must be rerendered rather than trusted by filename.
        (root / "data" / "jobs" / job / "frame-000001.png").write_bytes(b"interrupted frame")
        call("resume_render", job_id=job)
        deadline = time.monotonic() + 30
        while time.monotonic() < deadline:
            status = call("get_render_progress", job_id=job)["job"]
            if status["status"] == "running":
                break
            assert status["status"] != "failed", status
            time.sleep(0.05)
        else:
            raise AssertionError("resume never entered running state")
        # Also crash an active coordinator, including any frame child, then recover automatically.
        os.killpg(process.pid, signal.SIGKILL)
        process.wait(timeout=5)
        process = start()
        deadline = time.monotonic() + 120
        while time.monotonic() < deadline:
            status = call("get_render_progress", job_id=job)["job"]
            assert status["status"] != "failed", status
            if status["status"] == "complete":
                break
            time.sleep(0.4)
        else:
            raise AssertionError("video render deadline")
        assert status["completed"] == 120 and status["video"]
        assert hashlib.sha256(first.read_bytes()).hexdigest() == first_hash
        raw = subprocess.check_output(['ffmpeg','-v','error','-i',str(first),'-f','rawvideo','-pix_fmt','rgb24','pipe:1'])
        visible_actor_pixels = sum(raw[i+2] > raw[i]+20 and raw[i+2] > raw[i+1]+10 for i in range(0,len(raw),3))
        assert visible_actor_pixels > 20, f'Character is obscured: only {visible_actor_pixels} blue actor pixels'
        inspected = call("inspect_render", job_id=job, frame=1)
        assert inspected["width"] == 320 and inspected["height"] == 180
        frame_request = urllib.request.Request(base + inspected["path"], headers={"Authorization":"Bearer " + token})
        assert urllib.request.urlopen(frame_request, timeout=5).read(8) == b"\x89PNG\r\n\x1a\n"
        path = call("export_video", job_id=job)["path"]
        request = urllib.request.Request(base + path, headers={"Authorization":"Bearer " + token})
        video = artifacts / "verified-sequence.mp4"
        video.write_bytes(urllib.request.urlopen(request, timeout=10).read())
        (artifacts / "verified-frame.png").write_bytes(first.read_bytes())
        probe = json.loads(subprocess.check_output(["ffprobe","-v","error","-count_frames","-show_entries","stream=width,height,nb_read_frames","-of","json",str(video)]))
        assert probe["streams"][0] == {"width":320,"height":180,"nb_read_frames":"120"}, probe
        (artifacts / "evidence.json").write_text(json.dumps({"tools":len(tools),"objects":13,"rendered_frames":120,"recovered":True,"corrupt_frame_repaired":True,"visible_actor_pixels":visible_actor_pixels,"first_frame_sha256":first_hash,"ffprobe":probe}, indent=2))
        print("VERDICT: PASS — authenticated MCP → geometry → character → animation → camera → paused and active process interruptions → corrupt-frame repair → recovery → 120-frame MP4")
    finally:
        process.terminate()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()
        log.close()
