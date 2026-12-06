from __future__ import annotations

import pytest

from conftest import BashPtySession


def test_cd_unique_pinyin_dir(bash_pty: BashPtySession) -> None:
    """`cd zg<Tab>` should complete to the unique Chinese directory `中国/`."""
    res = bash_pty.complete("cd zg")
    assert res.line == "cd 中国/"


def test_cd_ignores_files_only_dirs(bash_pty: BashPtySession) -> None:
    """`cd cs<Tab>` should complete only to `测试目录/`, ignoring `测试文件.txt`."""
    res = bash_pty.complete("cd cs")
    assert res.line == "cd 测试目录/"


def test_ls_multi_candidates_double_tab(bash_pty: BashPtySession) -> None:
    """`ls py<Tab><Tab>` should list both `拼音.txt` and `朋友.txt`."""
    res = bash_pty.complete("ls py", tabs=2)
    assert "拼音.txt" in res.raw_output
    assert "朋友.txt" in res.raw_output


def test_nested_path_completion(bash_pty: BashPtySession) -> None:
    """Completing inside an already-entered Chinese directory should preserve the prefix."""
    res_dir = bash_pty.complete("cd 中国/bj")
    assert res_dir.line == "cd 中国/北京/"

    res_file = bash_pty.complete("ls 中国/sh")
    assert res_file.line.strip() == "ls 中国/上海.txt"


def test_path_with_spaces(bash_pty: BashPtySession) -> None:
    """Directories with spaces should be properly escaped by readline."""
    res = bash_pty.complete("cd nh")
    assert res.line == r"cd 你好\ 世界/"


def test_nested_path_with_spaces_quoted_and_escaped(bash_pty: BashPtySession) -> None:
    """Nested completion inside a directory with spaces should work for quotes and escapes."""
    res_single = bash_pty.complete("ls '你好 世界/cs")
    assert res_single.line.strip() == "ls '你好 世界/测试 文件.txt'"

    res_double = bash_pty.complete('ls "你好 世界/cs')
    assert res_double.line.strip() == 'ls "你好 世界/测试 文件.txt"'

    res_escaped = bash_pty.complete(r"ls 你好\ 世界/cs")
    assert res_escaped.line.strip() == r"ls 你好\ 世界/测试\ 文件.txt"


def test_scp_local_file_completion(bash_pty: BashPtySession) -> None:
    """`scp` / `scp -r` should complete local Chinese paths via `_comp_xfunc`."""
    res1 = bash_pty.complete("scp zg")
    assert res1.line.strip() == "scp 中国" or res1.line == "scp 中国/"

    res2 = bash_pty.complete("scp -r zg")
    assert res2.line.strip() == "scp -r 中国" or res2.line == "scp -r 中国/"


def test_tilde_home_completion(bash_pty: BashPtySession) -> None:
    """`~/...` completion should keep the `~/` prefix instead of expanding to full path."""
    res_dir = bash_pty.complete("cd ~/xz")
    assert res_dir.line == "cd ~/下载/"

    res_file = bash_pty.complete("ls ~/wd")
    assert res_file.line.strip() == "ls ~/文档.txt"


def test_env_var_path_completion(bash_pty: BashPtySession) -> None:
    """`$MYDIR/...` and `${MYDIR}/...` should preserve the env variable prefix."""
    res1 = bash_pty.complete("cd $MYDIR/hj")
    assert res1.line == "cd $MYDIR/环境目录/"

    res2 = bash_pty.complete("ls ${MYDIR}/hjwj")
    assert res2.line.strip() == "ls ${MYDIR}/环境文件.txt"


def test_dot_slash_minimal_completion(bash_pty: BashPtySession) -> None:
    """`./脚本文档.sh zg<Tab>` exercises `_comp_complete_minimal` hook for path-invoked commands."""
    res = bash_pty.complete("./脚本文档.sh zg")
    assert res.line == "./脚本文档.sh 中国/"


def test_pure_english_still_works(bash_pty: BashPtySession) -> None:
    """Native bash completion for pure English paths must remain intact."""
    res = bash_pty.complete("cd eng")
    assert res.line == "cd english_dir/"


def test_no_match_returns_instantly(bash_pty: BashPtySession) -> None:
    """Unmatched input should leave the buffer untouched without hanging."""
    res = bash_pty.complete("cd zzzzz")
    assert res.line == "cd zzzzz"


def test_shuangpin_mode_in_interactive_shell(bash_pty: BashPtySession) -> None:
    """Switching PINYIN_COMP_MODE inside the shell should immediately take effect."""
    bash_pty.run_cmd('export PINYIN_COMP_MODE="ShuangpinXiaohe"')
    # In Xiaohe Shuangpin, `中国` = `vsgo` (zh=v, ong=s, g=g, uo=o), `zg` prefix should not match
    res_no = bash_pty.complete("cd zg")
    assert res_no.line == "cd zg"

    res_yes = bash_pty.complete("cd vsgo")
    assert res_yes.line == "cd 中国/"


def test_menu_complete_forward_and_backward(bash_pty_menu: BashPtySession) -> None:
    """Test README's menu-complete & Shift-Tab backward cycling.

    Note: `bind -x` resets Readline's `rl_last_func`, so consecutive Tab / Shift-Tab
    keystrokes must be sent without an intervening probe.
    """
    first = bash_pty_menu.complete("ls py", tabs=2)
    second = bash_pty_menu.complete("ls py", tabs=3)

    bash_pty_menu.child.send("ls py\t\t\t\x1b[Z")
    back = bash_pty_menu.probe_line()
    bash_pty_menu.reset_line()

    seen = {first.line.strip(), second.line.strip()}
    assert seen == {"ls 拼音.txt", "ls 朋友.txt"}
    assert back.line.strip() == first.line.strip()
