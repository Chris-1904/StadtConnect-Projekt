"""Build and verify a local StadtConnect release from a fixed source state."""

import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import shutil
import stat
import subprocess
import sys
import tomllib


def output(*command):
    return subprocess.check_output(command, text=True).strip()


def source_digest():
    digest = hashlib.sha256()
    names = subprocess.check_output(
        ("git", "ls-files", "-z", "--cached", "--others", "--exclude-standard")
    )
    for name in sorted(set(names.split(b"\0")) - {b""}):
        path = Path(os.fsdecode(name))
        digest.update(name + b"\0")
        if path.is_symlink():
            digest.update(b"L" + os.readlink(path).encode())
        elif path.is_file():
            digest.update(b"X" if path.stat().st_mode & stat.S_IXUSR else b"F")
            with path.open("rb") as file:
                digest.update(hashlib.file_digest(file, "sha256").digest())
        else:
            digest.update(b"-")
        digest.update(b"\0")
    return digest.hexdigest()


def product_version():
    with Path("src/backend/Cargo.toml").open("rb") as file:
        version = tomllib.load(file)["workspace"]["package"]["version"]
    if re.fullmatch(r"(?:0|[1-9]\d*)(?:\.(?:0|[1-9]\d*)){2}", version) is None:
        raise ValueError("Produktversion muss eine stabile SemVer-Version sein")
    package = json.loads(Path("StadtConnect/package.json").read_text())
    lock = json.loads(Path("StadtConnect/package-lock.json").read_text())
    html = Path("StadtConnect/index.html").read_text()
    changelog = Path("CHANGELOG.md").read_text()
    expected = f'<meta name="stadtconnect-version" content="{version}">'
    if not (package["version"] == lock["version"] == lock["packages"][""]["version"] == version
            and expected in html and f"## [{version}] " in changelog):
        raise ValueError("Produktversion in Cargo, npm, HTML oder Changelog weicht ab")
    return version


def run_logged(command, path, env):
    with path.open("x") as log:
        result = subprocess.run(command, env=env, stdout=log, stderr=subprocess.STDOUT)
    if result.returncode:
        raise ValueError(f"{' '.join(command[:2])} endete mit Status {result.returncode} ({path})")


def main():
    os.chdir(Path(__file__).resolve().parents[1])
    os.umask(0o077)
    status = output("git", "status", "--porcelain=v1", "--untracked-files=all")
    if status and os.environ.get("RELEASE_CANDIDATE") != "1":
        raise ValueError("Arbeitsbaum hat Änderungen. Lokalen Kandidaten mit RELEASE_CANDIDATE=1 prüfen.")
    commit = output("git", "rev-parse", "HEAD")
    source = source_digest()
    version = product_version()
    kind = "candidate" if status else "release"
    project = f"stadtconnect-{kind}-{version.replace('.', '-')}-{source[:12]}-{secrets.token_hex(4)}"
    artifact = Path("release-artifacts", project).resolve()
    artifact.mkdir(parents=True)
    print(f"Lokale {kind}-Artefakte unter {artifact}", flush=True)

    services = ("frontend", "backend", "postgres")
    images = {service: f"{project}-{service}" for service in services}
    overlay = artifact / "compose.images.yaml"
    overlay.write_text("services:\n" + "".join(
        f"  {service}:\n    image: {images[image]}\n    build: !reset null\n"
        for service, image in (
            ("frontend", "frontend"), ("backend", "backend"), ("postgres", "postgres"),
            ("provision", "backend"), ("migrate", "backend"),
        )
    ))
    env = os.environ.copy()
    for key in ("POSTGRES_PASSWORD", "STADTCONNECT_MIGRATOR_PASSWORD", "STADTCONNECT_APP_PASSWORD",
                "STADTCONNECT_RATE_LIMIT_KEY", "STADTCONNECT_PROXY_KEY"):
        env[key] = secrets.token_hex(32)
    compose = ("docker", "compose", "--env-file", "/dev/null", "--project-name", project)
    run_logged((*compose, "build", *services), artifact / "build.log", env)
    image_ids = {image: output("docker", "image", "inspect", "--format", "{{.Id}}", image)
                 for image in images.values()}
    env.update(STADTCONNECT_TEST_IMAGE_OVERLAY=str(overlay), STADTCONNECT_RELEASE_VERSION=version)
    run_logged(("make", "test"), artifact / "test.log", env)
    if output("git", "rev-parse", "HEAD") != commit or source_digest() != source:
        raise ValueError("Quellstand hat sich seit Beginn geändert")
    if any(output("docker", "image", "inspect", "--format", "{{.Id}}", image) != image_id
           for image, image_id in image_ids.items()):
        raise ValueError("Laufzeit-Image hat sich seit dem Build geändert")

    coverage_path = Path("coverage/backend-unit/llvm-cov.json")
    coverage = json.loads(coverage_path.read_text())["data"][0]["totals"]["lines"]
    shutil.copyfile(coverage_path, artifact / "llvm-cov.json")
    for filename in ("compose.yaml", "CHANGELOG.md"):
        shutil.copyfile(filename, artifact / filename)
    archive = artifact / "images.tar"
    subprocess.run(("docker", "image", "save", "--output", archive, *images.values()), check=True)
    files = {}
    for path in sorted(artifact.iterdir()):
        with path.open("rb") as file:
            files[path.name] = hashlib.file_digest(file, "sha256").hexdigest()
    manifest = {
        "product_version": version, "kind": kind, "commit": commit, "git_status": status,
        "source_sha256": source, "image_ids": image_ids,
        "test": {"command": "make test", "exit_code": 0, "core_line_coverage": coverage},
        "tools": {
            "docker": output("docker", "info", "--format", "{{.ServerVersion}}"),
            "compose": output("docker", "compose", "version", "--short"),
            "rust": output("rustc", "--version"),
            "node": output("node", "--version"),
        },
        "sha256": files,
    }
    (artifact / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"Version {version} geprüft. Manifest: {artifact / 'manifest.json'}")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
