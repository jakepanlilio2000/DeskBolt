"""Verify wiki output against real published tags and subsequent commits."""

import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from render_wiki import latest_release, validate, wiki_pages
from update_changelog import git


class WikiTests(unittest.TestCase):
    def setUp(self) -> None:
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.repo = Path(temp.name)
        self.url = "https://github.com/example/DeskBolt"
        git(self.repo, "init", "--quiet")
        git(self.repo, "config", "user.name", "Wiki Test")
        git(self.repo, "config", "user.email", "wiki@example.invalid")
        self.write("Cargo.toml", '[workspace.package]\nversion = "1.0.0-beta1"\n')
        self.write("README.md", "## Core Capabilities\n\n- Clipboard sync\n\n## Quick Start\n\nConnect a host.\n")
        self.write("CHANGELOG.md", "# Changelog\n\n## 1.0.0-beta1\n\n- Initial release\n")
        shutil.copytree(Path(__file__).resolve().parents[1] / "docs/wiki", self.repo / "docs/wiki")
        self.commit("feat: initial release")
        git(self.repo, "tag", "v1.0.0-beta1")

    def write(self, path: str, content: str) -> None:
        (self.repo / path).write_text(content, encoding="utf-8")

    def commit(self, subject: str) -> str:
        git(self.repo, "add", "--", ".")
        git(self.repo, "commit", "--quiet", "--allow-empty", "-m", subject)
        return git(self.repo, "rev-parse", "--short", "HEAD").strip()

    def test_published_history_and_later_commits_stay_current(self) -> None:
        initial = wiki_pages(self.repo, self.url, "v1.0.0-beta1")
        self.assertIn("current source is covered", initial["Release-History.md"])
        self.write("Cargo.toml", '[workspace.package]\nversion = "1.0.0-beta2"\n')
        self.write("CHANGELOG.md", "# Changelog\n\n## 1.0.0-beta2\n\n- Candidate notes\n")
        self.write("README.md", "## Core Capabilities\n\n- File sync\n\n## Quick Start\n\n### Linux\n\nOpen the viewer.\n")
        first = self.commit("feat: add file sync")
        second = self.commit("docs: describe [Linux] setup")
        self.commit("chore(release): bump version to v1.0.0-beta2 [skip ci]")
        pages = wiki_pages(self.repo, self.url, "v1.0.0-beta1")
        self.assertIn("releases/tag/v1.0.0-beta1", pages["Home.md"])
        self.assertIn("**Workspace version** `1.0.0-beta2`", pages["Home.md"])
        self.assertIn("File sync", pages["Home.md"])
        self.assertIn("### Linux", pages["Setup-and-Controls.md"])
        history = pages["Release-History.md"]
        self.assertIn(f"{self.url}/commit/{first}", history)
        self.assertIn(f"{self.url}/commit/{second}", history)
        self.assertIn(r"\[Linux\]", history)
        self.assertIn("Initial release", history)
        self.assertNotIn("Candidate notes", history)
        self.assertNotIn("bump version", history)

    def test_all_guides_follow_feature_push_and_publication(self):
        before = wiki_pages(self.repo, self.url, "v1.0.0-beta1")
        public = {name for name in before if not name.startswith("_")}
        self.assertEqual(len(public), 17)
        self.assertEqual(set(before) - public, {"_Sidebar.md", "_Footer.md"})
        self.write("docs/wiki/Android-Guide.md", "New touch control\n\n{{android_status}}\n{{android_digest}}")
        self.commit("docs: describe touch control")
        (self.repo / "android").mkdir()
        self.write("android/Touch.kt", "example")
        feature = self.commit("feat: support [touch] control")
        pending = wiki_pages(self.repo, self.url, "v1.0.0-beta1", {})
        for name in public:
            self.assertIn(f"Source {feature[:7]}", pending[name])
            self.assertNotEqual(before[name], pending[name])
            self.assertIn("v1.0.0-beta1", pending[name])
        android = pending["Android-Guide.md"]
        self.assertIn("New touch control", android)
        self.assertIn("- **In development**", android)
        self.assertIn(r"support \[touch\]", android)
        self.assertNotIn(r"support \[touch\]", pending["Recording-and-Replay.md"])
        self.assertIn("no APK", android)
        self.assertNotIn("-android.apk", android)
        self.write("Cargo.toml", '[workspace.package]\nversion = "1.0.0-beta2"\n')
        self.write("CHANGELOG.md", "# Changelog\n\n## 1.0.0-beta2\n\n- Touch control\n")
        self.commit("chore(release): bump version to v1.0.0-beta2 [skip ci]")
        git(self.repo, "tag", "v1.0.0-beta2")
        assets = {"DeskBolt-v1.0.0-beta2-android.apk": "sha256:" + "a" * 64}
        pages = wiki_pages(self.repo, self.url, "v1.0.0-beta2", assets)
        for name in public:
            self.assertIn("/releases/tag/v1.0.0-beta2", pages[name])
            self.assertNotIn("- **In development**", pages[name])
        self.assertIn("a" * 64, pages["Android-Guide.md"])
        self.assertIn("v1.0.0-beta2-android.apk", pages["Installation-and-Updates.md"])
        self.assertIn("Touch control", pages["Release-History.md"])
        self.assertEqual(pages, wiki_pages(self.repo, self.url, "v1.0.0-beta2", assets))

    def test_release_metadata_selects_published_prerelease_and_ignores_drafts(self):
        path = self.repo / "releases.jsonl"
        data = [
            dict(tag_name="v1.0.0-beta2", published_at="2026-02-03", prerelease=True,
                 assets=[dict(name="app.apk", digest=None)]),
            dict(tag_name="v2.0.0", published_at="2026-02-04", draft=True, assets=[]),
            dict(tag_name="v1.0.0", published_at="2026-01-01", assets=[]),
            dict(tag_name="v3.0.0", published_at=None, assets=[]),
        ]
        path.write_text("\n".join(map(json.dumps, data)), encoding="utf-8")
        self.assertEqual(latest_release(path), ("v1.0.0-beta2", {"app.apk": ""}))
        path.write_text("", encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "No published release"):
            latest_release(path)

    def test_invalid_inventory_links_and_placeholders_fail_before_publish(self):
        pages = wiki_pages(self.repo, self.url, "v1.0.0-beta1")
        missing = pages.copy()
        del missing["Android-Guide.md"]
        for invalid in [missing, dict(pages, **{"_Sidebar.md": "Incomplete"}),
                        dict(pages, **{"User-Guide.md": "{{unknown}}"}),
                        dict(pages, **{"Home.md": f"[broken]({self.url}/wiki/Not-Here)"})]:
            with self.assertRaises(ValueError):
                validate(invalid, self.url)

    def test_staging_is_scoped_and_repeatable(self):
        with tempfile.TemporaryDirectory() as temp:
            wiki = Path(temp)
            git(wiki, "init", "--quiet")
            other = wiki / "Local-Notes.md"
            other.write_text("Keep me", encoding="utf-8")
            command = [sys.executable, "-B", str(Path(__file__).with_name("render_wiki.py").resolve()),
                       "--tag", "v1.0.0-beta1", "--url", self.url, "--output", str(wiki), "--stage"]
            subprocess.run(command, cwd=self.repo, check=True, timeout=60)
            managed = git(wiki, "diff", "--cached", "--name-only").splitlines()
            self.assertEqual(len(managed), 19)
            self.assertNotIn(other.name, managed)
            self.assertEqual(other.read_text(encoding="utf-8"), "Keep me")
            tree = git(wiki, "write-tree")
            subprocess.run(command, cwd=self.repo, check=True, timeout=60)
            self.assertEqual(tree, git(wiki, "write-tree"))


if __name__ == "__main__":
    unittest.main()
