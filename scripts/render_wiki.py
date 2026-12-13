#!/usr/bin/env python3
"""Build the public wiki from the default branch and published release metadata."""

import argparse
import json
import re
from pathlib import Path
from urllib.parse import quote

from bump_version import parse_version, read_workspace_version
from update_changelog import RELEASE_COMMIT, git

VIEWER = "crates/deskbolt-viewer/src/"
HOST = "crates/deskbolt-server/src/"
PROTO = "crates/deskbolt-proto/src/"

# A guide also tracks its own Markdown. Keep changes specific to each task.
TOPICS = {
    "User-Guide": ["README.md", "crates/", "android/", "packaging/"],
    "First-Connection": [VIEWER+"session.rs", VIEWER+"endpoint.rs", HOST+"net.rs", HOST+"main.rs", PROTO+"auth.rs"],
    "Installation-and-Updates": ["packaging/", ".github/workflows/version-and-release.yml"],
    "Android-Guide": ["android/", VIEWER+"mobile_input.rs", HOST+"platform/android.rs", HOST+"android_settings.rs", VIEWER+"endpoint.rs"],
    "Host-Settings-and-Access": [HOST+"accounts.rs", HOST+"config.rs", HOST+"net.rs"],
    "Address-Book-and-Connections": [VIEWER+"db.rs", VIEWER+"palette.rs", VIEWER+"net_tools.rs", VIEWER+"endpoint.rs"],
    "Desktop-Workspace": [VIEWER+f+".rs" for f in ("ui", "panes", "monitor_workspace", "quality_hud", "cursor")],
    "Clipboard-and-Files": [VIEWER+"editor.rs", VIEWER+"sftp_sync.rs", VIEWER+"typing.rs",
                            HOST+"files.rs", PROTO+"hash_tree.rs", PROTO+"partial_file.rs"],
    "Audio-and-Collaboration": [VIEWER+"comms_ui.rs", VIEWER+"annotations.rs",
                                VIEWER+"ghost_cursor.rs", HOST+"voice.rs"],
    "Recording-and-Replay": [VIEWER+"recording.rs", VIEWER+"recording_export.rs", VIEWER+"replay.rs"],
    "Fleet-and-Reports": ["crates/deskbolt-cli/", VIEWER+"fleet.rs", HOST+"sysadmin.rs"],
    "Wake-and-Hardware-Health": [VIEWER+"wake.rs", VIEWER+"health.rs", VIEWER+"oob.rs"],
    "Package-Builder": ["crates/deskbolt-pkg-builder/", "packaging/"],
    "Troubleshooting": ["README.md", "crates/", "android/"],
}
GENERATED = {"Home", "Setup-and-Controls", "Release-History"}
NAVIGATION = {"_Sidebar", "_Footer"}


def section(readme: str, heading: str) -> str:
    start = f"## {heading}\n"
    if start not in readme:
        raise ValueError(f"README is missing {heading!r}")
    return readme.split(start, 1)[1].split("\n## ", 1)[0].strip()


def latest_release(path: Path) -> tuple[str, dict[str, str]]:
    # The workflow supplies one JSON object per release, including prereleases.
    releases = (json.loads(line) for line in path.read_text("utf-8-sig").splitlines() if line.strip())
    newest = max((r for r in releases if r.get("published_at") and not r.get("draft")),
                 key=lambda r: r["published_at"], default=None)
    if not newest:
        raise ValueError("No published release available")
    assets = {a["name"]: a.get("digest") or "" for a in newest["assets"]}
    return newest["tag_name"], assets


def release_fields(url: str, tag: str, assets: dict[str, str] | None) -> dict[str, str]:
    release = f"{url}/releases/tag/{tag}"
    links = []
    for name in sorted(assets or {}):
        if re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._+-]*", name):
            links.append(f"- [`{name}`]({url}/releases/download/{tag}/{quote(name)})")
    apk = f"DeskBolt-{tag}-android.apk"
    status = f"Check [{tag}]({release}) for a signed Android package."
    digest = "Compare your APK with the checksum list for the release you downloaded."
    label = "APK when available"
    if assets is not None:
        if apk in assets:
            label = "`android.apk`"
            status = f"Download [`{apk}`]({url}/releases/download/{tag}/{apk}) from [{tag}]({release})."
            if re.fullmatch(r"sha256:[0-9a-fA-F]{64}", assets[apk]):
                digest = f"The **{tag} APK file** SHA-256 is\n\n```text\n{assets[apk][7:]}\n```"
        else:
            label = "No APK in this release"
            status = f"**{tag} has no APK.** Check [Releases]({url}/releases) for a signed Android build."
    return {
        "tag": tag, "repo": url, "android_status": status, "android_digest": digest,
        "android_row": f"| Android | {label} | [Viewer and attended screen sharing]({url}/wiki/Android-Guide) |",
        "downloads": (f"### Files published for {tag}\n\n" + "\n".join(links)
                      if links else f"[Check the release files]({release})."),
    }


def commits(repo: Path, url: str, *args: str) -> dict[str, str]:
    fields = git(repo, "log", "-z", "--format=%H%x00%h%x00%s", *args).split("\0")
    result = {}
    for sha, short, subject in zip(fields[::3], fields[1::3], fields[2::3]):
        if not RELEASE_COMMIT.fullmatch(subject):
            plain = re.sub(r"([\\<>&\[\]*_`~])", r"\\\1", subject)
            result[sha] = f"{plain} ([{short}]({url}/commit/{short}))"
    return result


def validate(pages: dict[str, str], url: str) -> None:
    public = GENERATED | set(TOPICS)
    if set(pages) != {name + ".md" for name in public | NAVIGATION}:
        raise ValueError("Unexpected wiki page inventory")
    for name, body in pages.items():
        if not body.strip() or body.count("```") % 2 or re.search(r"\{\{\w+\}\}", body):
            raise ValueError(f"Incomplete wiki page: {name}")
        targets = set(re.findall(re.escape(url + "/wiki/") + r"([A-Za-z0-9_-]+)", body))
        if targets - public:
            raise ValueError(f"Broken links in {name}: {sorted(targets - public)}")
        if name == "_Sidebar.md" and targets != public:
            raise ValueError(f"Sidebar missing: {sorted(public - targets)}")


def wiki_pages(repo: Path, url: str, tag: str, assets: dict[str, str] | None = None) -> dict[str, str]:
    if not tag.startswith("v") or tag.strip() != tag:
        raise ValueError(f"Invalid release tag {tag!r}")
    parse_version(tag[1:])
    reference = f"refs/tags/{tag}"
    git(repo, "merge-base", "--is-ancestor", reference, "HEAD")
    readme = (repo / "README.md").read_text(encoding="utf-8")
    workspace = read_workspace_version(repo / "Cargo.toml")
    published = git(repo, "show", f"{reference}:CHANGELOG.md")
    head = git(repo, "rev-parse", "HEAD").strip()
    pending = commits(repo, url, f"{reference}..HEAD")
    changes = "\n".join("- " + line for line in pending.values()) or "The current source is covered by the latest release."
    banner = (
        f"**Latest published version** [{tag}]({url}/releases/tag/{tag}) · "
        f"**Workspace version** `{workspace}` · [Source {head[:7]}]({url}/tree/{head})\n\n"
    )
    pages = {
        "Home.md": (
            "DeskBolt is a self-hosted remote desktop, file transfer, and system administration suite.\n\n"
            f"[User guide]({url}/wiki/User-Guide) · [First connection]({url}/wiki/First-Connection) · "
            f"[Setup and controls]({url}/wiki/Setup-and-Controls) · [Release history]({url}/wiki/Release-History)\n\n"
            f"## Core capabilities\n\n{section(readme, 'Core Capabilities')}\n"
        ),
        "Setup-and-Controls.md": (
            f"{section(readme, 'Quick Start')}\n\n"
            f"See the [developer reference]({url}#developer-reference) for source builds.\n"
        ),
        "Release-History.md": (
            f"## Commits since [{tag}]({url}/releases/tag/{tag})\n\n{changes}\n\n"
            f"{published.removeprefix('# Changelog').strip()}\n"
        ),
    }
    fields = release_fields(url, tag, assets)
    for path in sorted((repo / "docs/wiki").glob("*.md")):
        template = path.read_text(encoding="utf-8").strip()
        if not template or path.stem not in NAVIGATION | set(TOPICS):
            raise ValueError(f"Unexpected or empty wiki template: {path.name}")
        body = re.sub(r"\{\{(\w+)\}\}", lambda m: fields[m[1]], template)
        if path.stem in TOPICS:
            paths = [path.relative_to(repo).as_posix(), *TOPICS[path.stem]]
            recent = commits(repo, url, "-3", "HEAD", "--", *paths)
            if recent:
                body += "\n\n## Recent changes\n\n" + "\n".join(
                    "- " + ("**In development** · " if sha in pending else "") + line
                    for sha, line in recent.items()
                )
        pages[path.name] = body + "\n"
    for name in GENERATED | set(TOPICS):
        key = name + ".md"
        if key in pages:
            pages[key] = banner + pages[key]
    validate(pages, url)
    return pages


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--tag", help="Preview a tag without online release metadata")
    source.add_argument("--releases", type=Path, help="Published releases in JSON Lines format")
    parser.add_argument("--url", required=True)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--stage", action="store_true", help="Stage only managed wiki files")
    args = parser.parse_args()
    tag, assets = latest_release(args.releases) if args.releases else (args.tag, None)
    pages = wiki_pages(Path.cwd(), args.url.rstrip("/"), tag, assets)
    args.output.mkdir(parents=True, exist_ok=True)
    for name, content in pages.items():
        path = args.output / name
        if path.is_symlink():
            raise ValueError(f"Refusing wiki symlink: {name}")
        path.write_text(content, encoding="utf-8", newline="\n")
    if args.stage:
        git(args.output, "add", "--", *sorted(pages))


if __name__ == "__main__":
    main()
