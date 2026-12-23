#!/usr/bin/env python3
"""Build a legal-account Modrinth pack for Frost Client (Minecraft 1.20.1 / Forge)."""
from __future__ import annotations

import hashlib
import json
import os
import sys
import urllib.parse
import urllib.request
import zipfile
from pathlib import Path
from urllib.parse import urlparse

MC_VERSION = "1.20.1"
FORGE_VERSION = "47.3.0"
PROJECTS = (
    ("embeddium", "forge", "mods"),
    ("oculus", "forge", "mods"),
    ("lite-shaders", None, "shaderpacks"),
)


def api_json(url: str):
    request = urllib.request.Request(
        url,
        headers={"User-Agent": "FrostClient-PackBuilder/1.0 (https://github.com/whywhiteline/ressst)"},
    )
    with urllib.request.urlopen(request, timeout=45) as response:
        return json.load(response)


def versions_url(project: str, loader: str | None) -> str:
    query = {"game_versions": json.dumps([MC_VERSION], separators=(",", ":"))}
    if loader:
        query["loaders"] = json.dumps([loader], separators=(",", ":"))
    return f"https://api.modrinth.com/v2/project/{project}/version?{urllib.parse.urlencode(query)}"


def choose_version(project: str, loader: str | None):
    versions = api_json(versions_url(project, loader))
    compatible = [
        v for v in versions
        if MC_VERSION in v.get("game_versions", [])
        and (loader is None or loader in v.get("loaders", []))
    ]
    if not compatible:
        raise RuntimeError(f"No compatible {project} version for Minecraft {MC_VERSION}")
    for version in compatible:
        if version.get("version_type") == "release":
            return version
    return compatible[0]


def pack_file(project: str, loader: str | None, destination_dir: str):
    version = choose_version(project, loader)
    candidates = [
        f for f in version.get("files", [])
        if f.get("primary") and isinstance(f.get("filename"), str)
    ]
    if not candidates:
        candidates = [
            f for f in version.get("files", [])
            if isinstance(f.get("filename"), str)
        ]
    if not candidates:
        raise RuntimeError(f"{project}: version has no downloadable files")
    file = candidates[0]
    filename = file["filename"]
    suffix = ".zip" if destination_dir == "shaderpacks" else ".jar"
    if not filename.lower().endswith(suffix):
        raise RuntimeError(f"{project}: unexpected file type: {filename!r}")
    if any(part in filename for part in ("/", "\\", "..")):
        raise RuntimeError(f"{project}: unsafe filename returned by API")

    url = file.get("url", "")
    host = (urlparse(url).hostname or "").lower()
    if urlparse(url).scheme != "https" or not (
        host == "cdn.modrinth.com" or host.endswith(".modrinth.com")
    ):
        raise RuntimeError(f"{project}: unexpected download host {host!r}")

    hashes = file.get("hashes", {})
    if not hashes.get("sha1") or not hashes.get("sha512"):
        raise RuntimeError(f"{project}: API did not provide required SHA-1/SHA-512 hashes")
    size = file.get("size")
    if not isinstance(size, int) or size <= 0:
        raise RuntimeError(f"{project}: API did not provide a valid file size")

    return {
        "path": f"{destination_dir}/{filename}",
        "hashes": {
            "sha1": hashes["sha1"],
            "sha512": hashes["sha512"],
        },
        "env": {"client": "required", "server": "unsupported"},
        "downloads": [url],
        "fileSize": size,
    }, filename, version.get("version_number", "unknown")


def main() -> int:
    if len(sys.argv) != 3:
        print("Usage: build_mrpack.py <frostclient.jar> <output.mrpack>", file=sys.stderr)
        return 2

    mod_jar = Path(sys.argv[1]).resolve()
    output = Path(sys.argv[2]).resolve()
    if not mod_jar.is_file():
        raise FileNotFoundError(mod_jar)

    run_number = os.environ.get("GITHUB_RUN_NUMBER", "local")
    files = []
    selected_versions = {}

    for project, loader, destination in PROJECTS:
        entry, filename, version_number = pack_file(project, loader, destination)
        files.append(entry)
        selected_versions[project] = version_number
        if project == "lite-shaders":
            shader_filename = filename

    index = {
        "formatVersion": 1,
        "game": "minecraft",
        "versionId": f"build-{run_number}",
        "name": "Frost Client",
        "summary": "Frost Client for Minecraft 1.20.1 with Forge, Oculus and E-LITE shaders with a low-performance preset recommendation.",
        "files": files,
        "dependencies": {
            "minecraft": MC_VERSION,
            "forge": FORGE_VERSION,
        },
    }

    oculus_config = (
        f"shaderPack={shader_filename}\n"
        "enableShaders=true\n"
        "enableDebugOptions=false\n"
        "disableUpdateMessage=false\n"
        "maxShadowRenderDistance=4\n"
        "colorSpace=SRGB\n"
    )

    output.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(output, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as pack:
        pack.writestr("modrinth.index.json", json.dumps(index, ensure_ascii=False, indent=2))
        pack.write(mod_jar, "overrides/mods/frostclient-1.0.0.jar")
        pack.writestr("overrides/config/oculus.properties", oculus_config)

    print(f"Created {output}")
    print(f"Included FrostClient.jar and selected shader {shader_filename}")
    print(f"Modrinth versions: {json.dumps(selected_versions, ensure_ascii=False)}")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except Exception as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        raise SystemExit(1)
