from __future__ import annotations

import dataclasses
import os
import re
import shutil
import subprocess
from pathlib import Path
from typing import Iterator

import pexpect
import pytest

REPO_ROOT = Path(__file__).resolve().parents[2]
HOOK_SCRIPT = REPO_ROOT / "scripts" / "bash_pinyin_completion"

PROMPT = "/@ "
PROMPT_RE = r"/@ $"
PROBE_KEYS = "\x18\x10"  # Ctrl-X Ctrl-P
PROBE_RE = re.compile(r"__BUF__<(.*?)>__PT__<(\d+)>__END__", re.DOTALL)

BASH_COMPLETION_CANDIDATES = [
    "/usr/share/bash-completion/bash_completion",
    "/etc/bash_completion",
    "/opt/homebrew/share/bash-completion/bash_completion",
    "/usr/local/share/bash-completion/bash_completion",
]


@dataclasses.dataclass
class CompletionResult:
    line: str
    point: int
    raw_output: str


def find_bash_bin() -> str:
    bash_bin = os.environ.get("BASH_BIN") or shutil.which("bash")
    if not bash_bin:
        pytest.skip("bash executable not found")
    out = subprocess.check_output(
        [bash_bin, "-c", 'printf "%s.%s" "${BASH_VERSINFO[0]}" "${BASH_VERSINFO[1]}"'],
        text=True,
    )
    major, minor = (int(x) for x in out.split("."))
    if (major, minor) < (4, 4):
        pytest.skip(f"bash >= 4.4 required for bash-pinyin-completion (found {major}.{minor})")
    return bash_bin


def find_bash_completion() -> Path:
    env_path = os.environ.get("BASH_COMPLETION_PATH")
    candidates = [env_path] if env_path else BASH_COMPLETION_CANDIDATES
    for item in candidates:
        if item and Path(item).is_file():
            return Path(item)
    pytest.skip("bash-completion script not found (set BASH_COMPLETION_PATH to override)")


def find_matcher_bin() -> Path:
    env_bin = os.environ.get("PINYIN_COMP_BIN")
    if env_bin and Path(env_bin).is_file():
        return Path(env_bin)

    for profile in ("debug", "release"):
        candidate = REPO_ROOT / "target" / profile / "bash-pinyin-completion-rs"
        if candidate.is_file():
            return candidate

    which_bin = shutil.which("bash-pinyin-completion-rs")
    if which_bin:
        return Path(which_bin)

    pytest.skip(
        "bash-pinyin-completion-rs binary not found; run `cargo build` or set PINYIN_COMP_BIN"
    )


def detect_utf8_locale() -> str:
    try:
        locales = subprocess.check_output(["locale", "-a"], text=True, stderr=subprocess.DEVNULL)
        available = {line.strip() for line in locales.splitlines() if line.strip()}
        for preferred in ("C.UTF-8", "C.utf8", "en_US.UTF-8", "en_US.utf8", "zh_CN.UTF-8", "zh_CN.utf8"):
            if preferred in available:
                return preferred
    except Exception:
        pass
    return os.environ.get("LC_ALL") or os.environ.get("LANG") or "C.UTF-8"


@dataclasses.dataclass
class TestWorkspace:
    root: Path
    workdir: Path
    fake_home: Path
    env_dir: Path


@pytest.fixture(scope="session")
def test_workspace(tmp_path_factory: pytest.TempPathFactory) -> TestWorkspace:
    root = tmp_path_factory.mktemp("pinyin_comp_e2e")
    workdir = root / "work"
    fake_home = root / "home"
    env_dir = root / "envtarget"

    # Main working directory fixtures
    (workdir / "中国" / "北京").mkdir(parents=True)
    (workdir / "中国" / "上海.txt").write_text("shanghai\n", encoding="utf-8")
    (workdir / "中心").mkdir()
    (workdir / "拼音.txt").write_text("pinyin\n", encoding="utf-8")
    (workdir / "朋友.txt").write_text("pengyou\n", encoding="utf-8")
    (workdir / "你好 世界").mkdir()
    (workdir / "你好 世界" / "测试 文件.txt").write_text("space\n", encoding="utf-8")
    (workdir / "测试目录").mkdir()
    (workdir / "测试文件.txt").write_text("file\n", encoding="utf-8")
    (workdir / "english_dir").mkdir()
    (workdir / "english_file.txt").write_text("en\n", encoding="utf-8")

    # Japanese fixtures for Romaji completion
    (workdir / "音楽").mkdir()
    (workdir / "音楽" / "グランツーリスモ オリジナル・ゲームサウンドトラック.flac").write_text(
        "gt\n", encoding="utf-8"
    )
    (workdir / "水樹奈々 - 七色ジェネレータ").mkdir()
    (workdir / "おはよう.txt").write_text("ohayo\n", encoding="utf-8")
    (workdir / "にはお.txt").write_text("nihao\n", encoding="utf-8")

    script_file = workdir / "脚本文档.sh"
    script_file.write_text("#!/usr/bin/env bash\necho ok\n", encoding="utf-8")
    script_file.chmod(0o755)

    # Fake HOME fixtures for ~/ completion
    (fake_home / "下载").mkdir(parents=True)
    (fake_home / "文档.txt").write_text("doc\n", encoding="utf-8")

    # Environment variable directory fixtures for $MYDIR/ completion
    (env_dir / "环境目录").mkdir(parents=True)
    (env_dir / "环境文件.txt").write_text("env\n", encoding="utf-8")

    return TestWorkspace(root=root, workdir=workdir, fake_home=fake_home, env_dir=env_dir)


class BashPtySession:
    """Interactive bash PTY session with synchronous READLINE_LINE probing."""

    def __init__(
        self,
        *,
        bash_bin: str,
        bash_completion: Path,
        matcher_bin: Path,
        workspace: TestWorkspace,
        inputrc_content: str = "",
        extra_env: dict[str, str] | None = None,
        tmp_dir: Path,
    ) -> None:
        self.workspace = workspace
        inputrc_path = tmp_dir / "inputrc"
        inputrc_path.write_text(inputrc_content, encoding="utf-8")

        rcfile_path = tmp_dir / "bashrc"
        rcfile_path.write_text(
            "\n".join(
                [
                    "set +o history",
                    f"export PS1='{PROMPT}'",
                    "export PS2='> '",
                    "bind 'set enable-bracketed-paste off'",
                    "bind 'set bell-style none'",
                    "bind 'set page-completions off'",
                    "bind 'set completion-query-items 0'",
                    "export BASH_COMPLETION_COMPAT_IGNORE='bash_pinyin_completion'",
                    f"source '{bash_completion}'",
                    f"source '{HOOK_SCRIPT}'",
                    "__pty_dump_line() {",
                    r"""    printf '\n__BUF__<%s>__PT__<%s>__END__\n' "$READLINE_LINE" "$READLINE_POINT" """,
                    "}",
                    r"""bind -x '"\C-x\C-p": __pty_dump_line'""",
                ]
            )
            + "\n",
            encoding="utf-8",
        )

        locale = detect_utf8_locale()
        env = {
            "PATH": f"{matcher_bin.parent}:/usr/local/bin:/usr/bin:/bin",
            "HOME": str(workspace.fake_home),
            "XDG_CACHE_HOME": str(workspace.root / "cache"),
            "TERM": "dumb",
            "LC_ALL": locale,
            "LANG": locale,
            "COLUMNS": "160",
            "LINES": "40",
            "INPUTRC": str(inputrc_path),
            "MYDIR": str(workspace.env_dir),
            "HISTFILE": "/dev/null",
        }
        if extra_env:
            env.update(extra_env)

        self.child = pexpect.spawn(
            bash_bin,
            ["--noprofile", "--rcfile", str(rcfile_path), "-i"],
            env=env,
            cwd=str(workspace.workdir),
            encoding="utf-8",
            codec_errors="replace",
            dimensions=(40, 160),
            timeout=10,
        )
        self.child.expect(PROMPT_RE)
        startup_out = self.child.before or ""
        if "No function _comp_compgen__call_builtin found" in startup_out:
            self.close()
            pytest.skip(f"bash-completion version unsupported: {startup_out.strip()}")

    def probe_line(self) -> CompletionResult:
        """Query the exact current READLINE_LINE and READLINE_POINT."""
        self.child.send(PROBE_KEYS)
        self.child.expect(PROBE_RE)
        assert self.child.match is not None
        return CompletionResult(
            line=self.child.match.group(1),
            point=int(self.child.match.group(2)),
            raw_output=self.child.before or "",
        )

    def reset_line(self) -> None:
        """Clear current input buffer with Ctrl-C and return to a clean prompt."""
        self.child.send("\x03")
        self.child.expect(PROMPT_RE)

    def complete(self, typed: str, tabs: int = 1) -> CompletionResult:
        """Type text, press Tab `tabs` times, capture READLINE_LINE + candidate output, then reset."""
        self.child.send(typed + ("\t" * tabs))
        res = self.probe_line()
        self.reset_line()
        return res

    def run_cmd(self, cmd: str) -> str:
        """Execute a command inside the interactive shell and wait for the next prompt."""
        self.child.sendline(cmd)
        self.child.expect(PROMPT_RE)
        return self.child.before or ""

    def close(self) -> None:
        if self.child.isalive():
            self.child.close(force=True)


@pytest.fixture
def bash_pty(
    test_workspace: TestWorkspace, tmp_path: Path
) -> Iterator[BashPtySession]:
    session = BashPtySession(
        bash_bin=find_bash_bin(),
        bash_completion=find_bash_completion(),
        matcher_bin=find_matcher_bin(),
        workspace=test_workspace,
        tmp_dir=tmp_path,
    )
    try:
        yield session
    finally:
        session.close()


@pytest.fixture
def bash_pty_menu(
    test_workspace: TestWorkspace, tmp_path: Path
) -> Iterator[BashPtySession]:
    """Interactive bash session configured with README's recommended menu-complete inputrc."""
    inputrc = "\n".join(
        [
            "set show-all-if-ambiguous on",
            "set menu-complete-display-prefix on",
            "TAB: menu-complete",
            '"\\e[Z": menu-complete-backward',
        ]
    ) + "\n"
    session = BashPtySession(
        bash_bin=find_bash_bin(),
        bash_completion=find_bash_completion(),
        matcher_bin=find_matcher_bin(),
        workspace=test_workspace,
        inputrc_content=inputrc,
        tmp_dir=tmp_path,
    )
    try:
        yield session
    finally:
        session.close()
