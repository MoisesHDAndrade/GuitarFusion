import importlib.util
import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

SOURCE = Path(__file__).resolve().parent.parent


def create_fixture(root, version="0.1.0"):
    for name in (
        ".gitignore", "VERSION", "CHANGELOG.md", "Cargo.lock", "package.json",
        "package-lock.json", "src-tauri/Cargo.toml", "src-tauri/tauri.conf.json",
        "tools/release.py",
    ):
        target = root / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(SOURCE / name, target)
    spec = importlib.util.spec_from_file_location("fixture_release", root / "tools/release.py")
    release = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(release)
    release.ROOT = root
    release.update_versions(version)
    (root / "CHANGELOG.md").write_text("# Changelog\n\n")
    return release


class ReleaseTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        create_fixture(self.root)
        self.git("init", "-q")
        self.git("config", "user.name", "Release Test")
        self.git("config", "user.email", "release-test@example.invalid")
        self.git("add", ".")
        self.git("commit", "-qm", "chore: initial state")

    def tearDown(self):
        self.tmp.cleanup()

    def git(self, *args):
        return subprocess.run(
            ["git", *args], cwd=self.root, check=True, capture_output=True, text=True
        ).stdout.strip()

    def release(self, *args, check=True):
        return subprocess.run(
            ["python3", "tools/release.py", *args], cwd=self.root,
            check=check, capture_output=True, text=True,
        )

    def commit(self, subject):
        self.git("commit", "--allow-empty", "-qm", subject)

    def test_preview_and_release_synchronize_versions(self):
        self.commit("feat(audio): first feature")
        self.commit("feat(ui): second feature")
        self.commit("fix(audio): correct gain")
        preview = self.release("--dry-run").stdout
        self.assertIn("0.1.0 -> Next: 0.3.1", preview)
        self.assertEqual((self.root / "VERSION").read_text().strip(), "0.1.0")
        self.release("--no-build")
        self.assertEqual((self.root / "VERSION").read_text().strip(), "0.3.1")
        self.assertEqual(json.loads((self.root / "package-lock.json").read_text())["packages"][""]["version"], "0.3.1")
        self.assertIn("Versions match: 0.3.1", self.release("--check").stdout)
        self.assertEqual(self.git("tag", "--list"), "v0.3.1")
        self.assertIn("first feature", (self.root / "CHANGELOG.md").read_text())
        self.assertIn("Co-authored-by: Copilot", self.git("log", "-1", "--format=%B"))
        self.assertNotEqual(self.release("--dry-run", check=False).returncode, 0)

    def test_breaking_and_forced_bump(self):
        self.commit("feat!: change the interface")
        self.assertIn("Next: 1.0.0", self.release("--dry-run").stdout)
        self.assertIn("Next: 0.1.1", self.release("--dry-run", "--bump", "patch").stdout)

    def test_breaking_footer_is_a_major_release(self):
        self.git("commit", "--allow-empty", "-qm", "fix: change API", "-m", "BREAKING CHANGE: incompatible")
        self.assertIn("Next: 1.0.0", self.release("--dry-run").stdout)

    def test_release_uses_current_version_after_an_existing_release(self):
        release = create_fixture(self.root, version="0.2.0")
        self.assertEqual(release.checked_version(), (0, 2, 0))
        self.git("add", ".")
        self.git("commit", "-qm", "chore: update fixture version")
        self.commit("feat: another feature")
        self.assertIn("0.2.0 -> Next: 0.3.0", self.release("--dry-run").stdout)

    def test_pending_changes_require_message_and_confirmation(self):
        self.commit("fix: repair audio")
        (self.root / "extra.txt").write_text("untracked")
        result = self.release("--no-build", check=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("--message", result.stderr)
        result = self.release("--no-build", "-m", "fix: repair more", check=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("--yes", result.stderr)
        self.assertEqual(self.git("status", "--short"), "?? extra.txt")
        result = self.release("--dry-run", "-m", "invalid message", check=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Invalid commit message", result.stderr)
        (self.root / "VERSION").write_text("0.2.0\n")
        self.assertNotEqual(self.release("--check", check=False).returncode, 0)

    def test_pending_changes_are_previewed_committed_and_released(self):
        (self.root / "notes.txt").write_text("staged\n")
        self.git("add", "notes.txt")
        (self.root / "notes.txt").write_text("final contents\n")
        (self.root / ".env").write_text("ignored example\n")
        (self.root / "new.txt").write_text("new file\n")
        previous = self.git("rev-parse", "HEAD")
        status = self.git("status", "--short", "--untracked-files=all")
        preview = self.release("--dry-run", "-m", "fix: improve audio").stdout
        self.assertIn("0.1.0 -> Next: 0.1.1", preview)
        self.assertIn("notes.txt", preview)
        self.assertNotIn(".env", preview)
        self.assertEqual(self.git("rev-parse", "HEAD"), previous)
        self.assertEqual(self.git("status", "--short", "--untracked-files=all"), status)

        self.release("--no-build", "-m", "fix: improve audio", "--yes")
        self.assertEqual(self.git("log", "-1", "--format=%s"), "chore(release): v0.1.1")
        self.assertEqual(self.git("log", "-1", "--format=%s", "HEAD^"), "fix: improve audio")
        self.assertEqual(self.git("show", "HEAD^:notes.txt"), "final contents")
        self.assertEqual(self.git("show", "HEAD^:new.txt"), "new file")
        self.assertNotIn(".env", self.git("ls-tree", "-r", "--name-only", "HEAD"))
        self.assertIn("Co-authored-by: Copilot", self.git("log", "-1", "--format=%B", "HEAD^"))
        self.assertNotIn("`pending`", (self.root / "CHANGELOG.md").read_text())

    def test_pending_non_release_commit_is_not_tagged(self):
        (self.root / "notes.txt").write_text("documentation")
        output = self.release("--no-build", "-m", "docs: update notes", "--yes").stdout
        self.assertIn("no releasable commits", output)
        self.assertEqual(self.git("log", "-1", "--format=%s"), "docs: update notes")
        self.assertEqual(self.git("tag", "--list"), "")

    def test_commit_hook_changes_stop_the_release(self):
        (self.root / "notes.txt").write_text("before hook")
        hook = self.root / ".git/hooks/post-commit"
        hook.write_text("#!/bin/sh\nprintf 'after hook' > notes.txt\n")
        hook.chmod(0o755)
        result = self.release("--no-build", "-m", "fix: improve audio", "--yes", check=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("commit hook left uncommitted changes", result.stderr)
        self.assertEqual(self.git("log", "-1", "--format=%s"), "fix: improve audio")
        self.assertEqual(self.git("tag", "--list"), "")
        self.assertEqual((self.root / "VERSION").read_text().strip(), "0.1.0")

    def test_interactive_message_and_confirmation(self):
        spec = importlib.util.spec_from_file_location("release", self.root / "tools/release.py")
        release = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(release)
        with patch.object(release.sys.stdin, "isatty", return_value=True):
            with patch("builtins.input", return_value=" feat: add sound "):
                self.assertEqual(release.ask_for_message(), "feat: add sound")
            with patch("builtins.input", return_value="sim"):
                release.confirm_pending()
            with patch("builtins.input", return_value="no"):
                with self.assertRaisesRegex(ValueError, "Cancelled"):
                    release.confirm_pending()
            with patch("builtins.input", side_effect=EOFError):
                with self.assertRaisesRegex(ValueError, "Cancelled"):
                    release.ask_for_message()

    def test_first_commit_can_be_previewed_and_released(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            create_fixture(root)

            def run(*args):
                return subprocess.run(args, cwd=root, check=True, capture_output=True, text=True).stdout

            run("git", "init", "-q")
            run("git", "config", "user.name", "Release Test")
            run("git", "config", "user.email", "release-test@example.invalid")
            preview = run("python3", "tools/release.py", "--dry-run", "-m", "feat: initial project")
            self.assertIn("0.1.0 -> Next: 0.2.0", preview)
            self.assertNotEqual(subprocess.run(["git", "rev-parse", "--verify", "HEAD"], cwd=root, capture_output=True).returncode, 0)
            run("python3", "tools/release.py", "--no-build", "-m", "feat: initial project", "--yes")
            self.assertEqual(run("git", "tag", "--list").strip(), "v0.2.0")
            self.assertEqual(run("git", "log", "-1", "--format=%s", "HEAD^").strip(), "feat: initial project")
            self.assertIn("feat: initial project", run("git", "log", "--format=%s"))

    def test_no_git_updates_files_without_creating_a_tag(self):
        self.commit("fix: repair audio")
        previous = self.git("rev-parse", "HEAD")
        self.release("--no-git", "--no-build")
        self.assertEqual(self.git("rev-parse", "HEAD"), previous)
        self.assertEqual(self.git("tag", "--list"), "")
        self.assertEqual((self.root / "VERSION").read_text().strip(), "0.1.1")
        self.assertIn("Versions match: 0.1.1", self.release("--check").stdout)

    def test_build_failure_restores_all_release_files(self):
        self.commit("fix: repair audio")
        files = ("VERSION", "CHANGELOG.md", "Cargo.lock", "package.json", "package-lock.json",
                 "src-tauri/Cargo.toml", "src-tauri/tauri.conf.json")
        before = {name: (self.root / name).read_bytes() for name in files}
        fake_npm = self.root / "npm"
        fake_npm.write_text("#!/bin/sh\nexit 42\n")
        fake_npm.chmod(0o755)
        with patch.dict(os.environ, {"PATH": f"{self.root}{os.pathsep}{os.environ['PATH']}"}):
            result = self.release("--no-git", check=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual({name: (self.root / name).read_bytes() for name in files}, before)


if __name__ == "__main__":
    unittest.main()
