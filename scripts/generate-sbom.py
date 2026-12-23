#!/usr/bin/env python3
"""Inventory the locked Cargo graph and the verified, staged distribution tools."""
import argparse
import hashlib
import json
import subprocess
import sys
import tomllib
from pathlib import Path
from urllib.parse import quote

ROOT = Path(__file__).resolve().parents[1]
TARGETS = {"linux": "x86_64-unknown-linux-gnu", "windows": "x86_64-pc-windows-msvc"}


def file_hash(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def sha256(value):
    return {"alg": "SHA-256", "content": value}


def property_value(name, value):
    return {"name": f"clipx:{name}", "value": value}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("platform", choices=TARGETS)
    parser.add_argument("installer", type=Path, help="Final installer path, or - in inventory-only mode")
    parser.add_argument("tools", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--inventory-only", action="store_true",
                        help="Generate a local platform inventory without a final installer digest")
    args = parser.parse_args()
    if args.inventory_only != (args.installer == Path("-")):
        parser.error("Use - as the installer path only with --inventory-only")

    metadata = json.loads(subprocess.check_output([
        "cargo", "metadata", "--format-version", "1", "--locked",
        "--filter-platform", TARGETS[args.platform],
    ], cwd=ROOT))
    lock = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8"))
    checksums = {
        (p["name"], p["version"], p.get("source")): p.get("checksum")
        for p in lock["package"]
    }
    packages = {p["id"]: p for p in metadata["packages"]}
    nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}
    root_id = next(p["id"] for p in packages.values()
                   if p["name"] == "clipx-app" and p["id"] in metadata["workspace_members"])

    def ref(package_id):
        p = packages[package_id]
        if p["source"] == "registry+https://github.com/rust-lang/crates.io-index":
            return f"pkg:cargo/{quote(p['name'], safe='')}@{quote(p['version'], safe='')}"
        if p["source"] is None and package_id in metadata["workspace_members"]:
            return f"workspace:{p['name']}@{p['version']}"
        raise ValueError(f"Unrecognized package source: {p['name']} {p['source']}")

    def crate_component(package_id):
        p = packages[package_id]
        component = {
            "type": "library", "bom-ref": ref(package_id),
            "name": p["name"], "version": p["version"],
            "properties": [property_value("component-kind", "rust-crate")],
        }
        if p["source"]:
            digest = checksums[(p["name"], p["version"], p["source"])]
            if not digest:
                raise ValueError(f"Missing locked checksum for {p['name']}")
            component["purl"] = ref(package_id)
            component["hashes"] = [sha256(digest)]
            component["properties"].append(property_value("hash-scope", "Cargo source archive"))
        return component

    # Follow normal and build dependencies; exclude development-only edges.
    visited = set()
    pending = [root_id]
    dependencies = {}
    while pending:
        package_id = pending.pop()
        if package_id in visited:
            continue
        visited.add(package_id)
        children = {d["pkg"] for d in nodes[package_id]["deps"]
                    if any(k["kind"] != "dev" for k in d["dep_kinds"])}
        dependencies[ref(package_id)] = sorted(ref(child) for child in children)
        pending.extend(children - visited)

    components = [crate_component(p) for p in sorted(visited, key=ref) if p != root_id]
    external = json.loads((ROOT / "packaging/external-components.json").read_text(encoding="utf-8"))
    for tool in external[args.platform]:
        archive = ROOT / tool["download"]
        if file_hash(archive) != tool["sha256"]:
            raise ValueError(f"External source checksum mismatch: {archive}")
        runtime_input = "/" in tool["file"]
        binary = ROOT / tool["file"] if runtime_input else args.tools / tool["file"]
        tool_ref = f"external:{args.platform}:{tool['name']}@{tool['version']}"
        binary_hash = file_hash(binary)
        if tool.get("bundled_ejs_version"):
            if binary_hash != tool["sha256"]:
                raise ValueError(f"Staged yt-dlp checksum mismatch: {binary}")
            ejs_version = tool["bundled_ejs_version"]
            native = sys.platform == "win32" if args.platform == "windows" else sys.platform.startswith("linux")
            if native:
                # Diagnostics use no URL and execute only the verified standalone binary.
                probe = subprocess.run([
                    str(binary.resolve()), "--ignore-config", "--no-plugin-dirs", "--no-colors",
                    "--no-remote-components", "--verbose", "--simulate",
                ], capture_output=True, text=True, timeout=20, check=False)
                libraries = next((line.removeprefix("[debug] Optional libraries: ").split(", ")
                                  for line in probe.stderr.splitlines()
                                  if line.startswith("[debug] Optional libraries: ")), [])
                if f"yt_dlp_ejs-{ejs_version}" not in libraries:
                    raise ValueError("Verified yt-dlp does not report the expected bundled EJS version")
            ejs_ref = f"external:{args.platform}:yt-dlp-ejs@{ejs_version}"
            components.append({
                "type": "library", "bom-ref": ejs_ref, "name": "yt-dlp-ejs",
                "version": ejs_version, "purl": f"pkg:pypi/yt-dlp-ejs@{ejs_version}",
                "externalReferences": [{
                    "type": "vcs", "url": "https://github.com/yt-dlp/ejs",
                }],
                "properties": [
                    property_value("component-kind", "bundled-external-library"),
                    property_value("hash-scope", "covered by verified yt-dlp executable SHA-256"),
                ],
            })
            dependencies[tool_ref] = [ejs_ref]
        components.append({
            "type": "application", "bom-ref": tool_ref, "name": tool["name"],
            "version": tool["version"], "hashes": [sha256(binary_hash)],
            "externalReferences": [{
                "type": "distribution", "url": tool["url"],
                "hashes": [sha256(tool["sha256"])],
            }],
            "properties": [property_value("component-kind", "external-binary"),
                           property_value("hash-scope", "verified runtime input" if runtime_input else "staged executable")],
        })
        dependencies[ref(root_id)].append(tool_ref)

    version = packages[root_id]["version"]
    application = {
        "type": "application", "bom-ref": ref(root_id),
        "name": "ClipX", "version": version,
        "properties": [property_value("target", TARGETS[args.platform])],
    }
    if args.inventory_only:
        application["properties"].append(property_value("artifact-status", "inventory only; installer not built"))
    else:
        application["hashes"] = [sha256(file_hash(args.installer))]
        application["properties"].append(property_value("hash-scope", "final installer"))
    bom = {
        "$schema": "https://cyclonedx.org/schema/bom-1.6.schema.json",
        "bomFormat": "CycloneDX", "specVersion": "1.6", "version": 1,
        "metadata": {
            "component": application,
            "properties": [
                property_value("rust-coverage", "locked Cargo graph, normal and build edges"),
                property_value("external-coverage", "top-level bundled binaries and known EJS library; remaining internal dependencies unknown"),
            ],
        },
        "components": components,
        "dependencies": [{"ref": key, "dependsOn": sorted(values)}
                         for key, values in sorted(dependencies.items())],
        "compositions": [{"aggregate": "incomplete", "assemblies": [ref(root_id)]}],
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(bom, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"{args.output}: {len(components)} components")


if __name__ == "__main__":
    main()
