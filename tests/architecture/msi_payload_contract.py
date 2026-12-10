"""Extract a qualification MSI and exercise the client binaries from its embedded cabinet."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import xml.etree.ElementTree as ET

from layout_contract import digest
from profile_contract import verify as verify_profile


CLIENTS = {f"rl-{name}.exe" for name in ("broker", "cli", "desktop", "engine", "launcher", "setup")}


def extract_clients(msi, release, workspace):
    xml = workspace / "fixture.wxs"
    cabinet = workspace / "cabinet"
    subprocess.run([os.getenv("RLLAN_WIX", "wix"), "msi", "decompile", msi,
                    "-o", xml, "-x", cabinet, "-intermediateFolder", workspace / "work"],
                   cwd=workspace, check=True, timeout=90)
    package = ET.parse(xml).find("{*}Package")
    assert package is not None and package.get("Name") == "RL LAN Companion Qualification"
    assert package.get("UpgradeCode", "").strip("{}").upper() == "71513EBD-365A-4E97-9DB3-A5F08C19DAA7"
    executables = [file for file in package.findall(".//{*}File")
                   if file.attrib["Name"].lower().endswith(".exe")]
    expected = CLIENTS | {"LICENSE-APACHE", "LICENSE-MIT", "THIRD-PARTY-NOTICES.md"}
    assert sorted(file.attrib["Name"] for file in package.findall(".//{*}File")) == sorted(expected)
    assert sorted(file.attrib["Name"] for file in executables) == sorted(CLIENTS)
    siblings = package.findall(".//{*}Directory[@Id='INSTALLFOLDER']/{*}Component/{*}File")
    assert set(executables).issubset(siblings), "All client executables must share the installation folder"
    client = workspace / "client"
    client.mkdir()
    verified = {}
    for file in executables:
        name = file.attrib["Name"]
        file_id = file.attrib["Id"]
        source = (cabinet / Path(file.attrib["Source"]).relative_to("SourceDir")).resolve(strict=True)
        assert source.is_relative_to(cabinet)
        executable = client / name
        shutil.copyfile(source, executable)
        extracted_hash = digest(executable)
        release_hash = digest(release / name)
        assert extracted_hash == release_hash, f"Embedded {name} differs from {release / name}"
        verified[name] = {"cabinet_id": file_id, "bytes": executable.stat().st_size,
                          "sha256": extracted_hash, "release_sha256": release_hash}
    return client, verified


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--msi", type=Path, required=True)
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--report", type=Path, required=True)
    args = parser.parse_args()
    msi = args.msi.resolve(strict=True)
    release = args.bin.resolve(strict=True)
    parent = Path(__file__).resolve().parents[2] / ".local/qualification"
    parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=parent, prefix="msi-client-") as tmp:
        workspace = Path(tmp)
        client, verified = extract_clients(msi, release, workspace)
        result = verify_profile(client, workspace)
    evidence = {"msi": str(msi), "msi_sha256": digest(msi), "release_directory": str(release),
                "executables": verified, "profile_contract": result}
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(evidence, indent=2) + "\n", encoding="utf8")
    print("PASS six embedded client executables match the release build and the extracted CLI started its sibling engine")
