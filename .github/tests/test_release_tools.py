# Copyright 2026 SEIZIA (Jaeyoung Ko)
# SPDX-License-Identifier: Apache-2.0
import importlib.util
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("release_tools", Path(__file__).parents[1] / "release_tools.py")
tools = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tools)
SHA = "a" * 40

class ReleaseTests(unittest.TestCase):
    def test_real_manifest_and_bom_are_supported(self):
        manifest = '[workspace.package]\nversion = "1.2.3"\n'
        for prefix in ["", "\ufeff"]:
            self.assertEqual(tools.manifest_version(prefix+manifest),"1.2.3")
        actual = (Path(__file__).parents[2]/"Cargo.toml").read_text(encoding="utf-8")
        self.assertRegex(tools.manifest_version(actual),r"^[0-9]+\.[0-9]+\.[0-9]+$")

    def record(self, number=1, status="completed", conclusion="success", sha=SHA):
        return dict(id=number, head_sha=sha, event="push", status=status, conclusion=conclusion, html_url="test")

    def test_exact_success(self):
        with patch.object(tools, "api", return_value={"workflow_runs":[self.record()]}):
            self.assertEqual(tools.successful_run("owner/repo", SHA)["id"], 1)

    def test_no_missing_pending_failed_or_wrong_sha(self):
        for records in [[], [self.record(status="in_progress")], [self.record(conclusion="failure")], [self.record(sha="b"*40)]]:
            with patch.object(tools, "api", return_value={"workflow_runs":records}), self.assertRaises(ValueError):
                tools.successful_run("owner/repo", SHA)

    def test_old_success_cannot_hide_new_failure(self):
        with patch.object(tools, "api", return_value={"workflow_runs":[self.record(),self.record(2,conclusion="failure")]}), self.assertRaises(ValueError):
            tools.successful_run("owner/repo", SHA)

    def test_api_failure_is_not_success(self):
        with patch.object(tools, "api", side_effect=RuntimeError("offline")), self.assertRaises(RuntimeError):
            tools.successful_run("owner/repo", SHA)

    def test_all_five_nonempty_assets_required(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)
            with self.assertRaises(ValueError): tools.validate_assets(path)
            for name in tools.ASSETS: (path/name).write_bytes(name.encode())
            self.assertEqual(len(tools.validate_assets(path).splitlines()),5)
            name = next(iter(tools.ASSETS))
            (path/name).write_bytes(b"")
            with self.assertRaises(ValueError): tools.validate_assets(path)

    def test_published_release_is_never_overwritten(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)
            for name in tools.ASSETS: (path/name).write_bytes(b"asset")
            with patch.object(tools,"run",return_value='[[{"tag_name":"v1.0.0","draft":false}]]') as command:
                with self.assertRaises(ValueError): tools.publish("owner/repo","v1.0.0",path)
                self.assertEqual(command.call_count,1)

    def test_remote_corruption_never_promotes_draft(self):
        for corrupt in [False,True]:
            with tempfile.TemporaryDirectory() as temp:
                path=Path(temp)
                for name in tools.ASSETS: (path/name).write_bytes(name.encode())
                commands=[]
                def command(*args):
                    commands.append(args)
                    if args[:3]==("gh","release","download"):
                        remote=Path(args[args.index("--dir")+1])
                        for item in path.iterdir(): (remote/item.name).write_bytes(item.read_bytes())
                        if corrupt: (remote/next(iter(tools.ASSETS))).write_bytes(b"corrupted")
                    return ""
                with patch.object(tools,"find_release",return_value={"draft":True}),patch.object(tools,"run",side_effect=command):
                    if corrupt:
                        with self.assertRaises(ValueError): tools.publish("owner/repo","v1.0.0",path)
                    else: tools.publish("owner/repo","v1.0.0",path)
                promotions=[args for args in commands if args[:3]==("gh","release","edit")]
                self.assertEqual(len(promotions),0 if corrupt else 1)

    def test_ci_boots_every_runner_the_release_uses(self):
        # 2026-12-03: release.yml은 태그에서만 돈다 — 고정한 러너 이미지가 은퇴하면 되돌릴 수 없는 태그를 찍은
        # 뒤에야 드러난다(v0.7.6: macos-14). ci.yml의 release-runners가 같은 이름을 푸시마다 띄우고, 릴리스
        # 진입점이 그 CI의 성공을 요구한다. 두 목록이 갈리면 그 장치가 조용히 빈다.
        import re
        flows = Path(__file__).parents[1] / "workflows"
        release = (flows / "release.yml").read_text(encoding="utf-8")
        used = set(re.findall(r"^\s*- os: (\S+)\s*$", release, re.M))
        used |= set(re.findall(r"^\s*runs-on: ([a-z][\w.-]*)\s*$", release, re.M))
        block = (flows / "ci.yml").read_text(encoding="utf-8").split("release-runners:")[1]
        booted = set(re.search(r"os: \[([^\]]+)\]", block).group(1).replace(" ", "").split(","))
        self.assertGreaterEqual(len(used), 4)
        self.assertEqual(used, booted)
        # 공개 없는 맥 서명 시험은 릴리스의 맥 칸과 같은 러너에서 돌아야 릴리스를 대표한다
        trial = (flows / "macos-sign-check.yml").read_text(encoding="utf-8")
        self.assertEqual(
            set(re.findall(r"^\s*runs-on: (\S+)\s*$", trial, re.M)),
            {name for name in used if name.startswith("macos")},
        )

if __name__ == "__main__": unittest.main()
