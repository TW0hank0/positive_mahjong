# SPDX-License-Identifier: AGPL-3.0-only
# 版權所有 (C) 2026 TW0hank0
#
# 本檔案屬於 positive_mahjong 專案的一部分。
# 專案儲存庫：https://gitlab.com/TW0hank0/positive_mahjong
#
# 本程式為自由軟體：您可以根據自由軟體基金會發佈的 GNU Affero 通用公共授權條款
# 第 3 版（僅此版本）重新發佈及/或修改本程式。
#
# 本程式的發佈是希望它能發揮功用，但不提供任何擔保；
# 甚至沒有隱含的適銷性或特定目的適用性擔保。詳見 GNU Affero 通用公共授權條款。
#
# 您應該已經收到一份 GNU Affero 通用公共授權條款副本。
# 如果沒有，請參見 <https://www.gnu.org/licenses/>。

"""`positive_mahjong` script util"""

import datetime
import json
import os
import shutil
import subprocess
import sys
import time
import tomllib
from typing import Literal
lazy import selectors
lazy import socket

from colorama import Back, Fore
from rich import traceback as rtb

rtb.install(show_locals=True)

OWNER_NAME = "TW0hank0"
PROJECT_NAME = "positive_mahjong"
cache_commit_info: None | CommitInfo = None
cache_version: dict[Literal["file_workspace", "file_package", "cargo"], str | None] = {
    "file_workspace": None,
    "file_package": None,
    "cargo": None,
}


def init() -> None:
    for dir in ("artifacts", "auto_generated"):
        if os.path.exists(fix_path(dir)) is False:
            os.mkdir(fix_path(dir))


def build_license():
    print("Building licenses...")
    licenses_info = [
        ("ThirdPartyLicense-Rust.html", "about_html.hbs"),
        ("ThirdPartyLicense-Rust.json", "about_json.hbs"),
        ("ThirdPartyLicense-Rust.md", "about_markdown.hbs"),
    ]
    for output_file, template_name in licenses_info:
        _ = run_cmd(
            [
                "cargo",
                "about",
                "generate",
                "--output-file",
                fix_path("auto_generated", output_file),
                "--threshold",
                "1.0",
                fix_path("templates", template_name),
            ],
            cwd=fix_path(),
        )
    print("Indenting json file... ", end="")
    json_file_path = fix_path(
        "auto_generated",
        "ThirdPartyLicense-Rust.json",
    )
    with open(json_file_path, "r", encoding="utf-8") as f:
        json_data = json.load(f)
    with open(json_file_path, "w", encoding="utf-8") as f:
        json.dump(json_data, f, ensure_ascii=False, sort_keys=True, indent=4)
    print("Indented.")
    print("Copying ThirdPartyLicense.md... ", end="")
    _ = shutil.copyfile(
        fix_path(
            "auto_generated",
            "ThirdPartyLicense-Rust.md",
        ),
        fix_path(
            "docs",
            "src",
            "license",
            "ThirdPartyLicense-Rust.md",
        ),
    )
    print("Copied.")


def show_cmd(
    command: list[str],
) -> str:
    (twidth, _theight) = shutil.get_terminal_size()
    formatted = str(Back.LIGHTBLACK_EX)
    if len(" ".join(command)) <= twidth:
        formatted += " ".join(command)
    else:
        for count, cmd_part in enumerate(command):
            indent = "" if count == 0 else "  "
            suffix = "" if count == (len(command) - 1) else " \\"
            formatted += (
                indent
                + str(Back.LIGHTBLACK_EX)
                + cmd_part
                + suffix
                + str(Back.RESET)
                + "\n"
            )
        del cmd_part
    formatted += str(Back.RESET)
    return formatted


def show_output(name: str, content: str) -> str:
    formatted = ""
    if (content == "\n") or (content.strip() == ""):
        formatted += f"{Fore.MAGENTA}{name} does not have any content.{Fore.RESET}"
    else:
        formatted += f"{Fore.LIGHTBLACK_EX}---{Fore.RESET} {name}\n"
        line_num = 1
        for line in content.split("\n"):
            formatted += (
                f"{Fore.LIGHTBLACK_EX}{str(line_num).rjust(3)}|{Fore.RESET} {line}\n"
            )
            line_num += 1
        formatted += f"{Fore.LIGHTBLACK_EX}--- end-of {name}{Fore.RESET}"
    return formatted


def run_cmd(
    command: list[str],
    cwd: str | None = None,
    timeout: int = 60 * 5,
    stream: bool = False,
    exit_on_failed: bool = True,
    show_command: bool = True,
    impl_type: Literal["Popen", "run"] = "run",
    env: dict[str, str] | None = None,
) -> tuple[int, str, str]:
    """no output show when timeout on impl_type 'run'"""
    if show_command is True:
        print(
            f"{Fore.CYAN}Running command:{Fore.RESET}",
            end="",
        )
        if cwd is None:
            print()
        else:
            print(f"{Fore.LIGHTBLACK_EX} (at {cwd}){Fore.RESET}")
        print(show_cmd(command))
    sys.stdout.flush()
    pstdout = ""
    pstderr = ""
    start_time = time.time()
    if impl_type == "run":
        process = subprocess.run(
            command,
            check=False,
            cwd=cwd,
            stdout=sys.stdout if stream is True else subprocess.PIPE,
            stderr=sys.stderr if stream is True else subprocess.PIPE,
            timeout=timeout,
            env=env,
        )
        if process.stdout is not None:
            pstdout = process.stdout.decode()
        if process.stderr is not None:
            pstderr = process.stderr.decode()
    elif impl_type == "Popen":
        if sys.platform == "win32":
            try:
                test_sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
                test_sock.close()
            except OSError:
                pass
        process = subprocess.Popen(
            command,
            stderr=subprocess.PIPE,
            stdout=subprocess.PIPE,
            cwd=cwd,
        )
        if (process.stdout is not None) or (process.stderr is not None):
            sel = selectors.DefaultSelector()
            if process.stdout is not None:
                sel_key_stdout = sel.register(process.stdout, selectors.EVENT_READ)
            if process.stderr is not None:
                sel_key_stderr = sel.register(process.stderr, selectors.EVENT_READ)
        while True:
            if process.poll() is not None:
                break
            elif int(time.time() - start_time) > timeout:
                show_output(
                    "stdout",
                    "" if process.stdout is None else process.stdout.read().decode(),
                )
                show_output(
                    "stderr",
                    "" if process.stderr is None else process.stderr.read().decode(),
                )
                raise subprocess.TimeoutExpired(cmd=command, timeout=timeout)
            else:
                if (process.stdout is not None) or (process.stderr is not None):
                    events = sel.select(timeout=1.0)
                    events_sel_key = [event[0] for event in events]
                    if process.stdout is not None and sel_key_stdout in events_sel_key:
                        new = process.stdout.read().decode()
                        pstdout += new
                        if stream is True:
                            print(new, end="")
                    if process.stderr is not None and sel_key_stderr in events_sel_key:
                        new = process.stderr.read().decode()
                        pstderr += new
                        if stream is True:
                            print(new, end="")
                time.sleep(0.01)
        if (process.stdout is not None) or (process.stderr is not None):
            events = sel.select()
            events_sel_key = [event[0] for event in events]
            if process.stdout is not None and sel_key_stdout in events_sel_key:
                sel.unregister(process.stdout)
                new = process.stdout.read().decode()
                pstdout += new
                if stream is True:
                    print(new, end="")
            if process.stderr is not None and sel_key_stderr in events_sel_key:
                sel.unregister(process.stderr)
                new = process.stderr.read().decode()
                pstderr += new
                if stream is True:
                    print(new, end="")
            del sel
    end_time = time.time()
    process_time = end_time - start_time
    if int(process_time) > 1:
        process_time_str = f"({process_time:.3f} secs)"
    else:
        process_time_str = ""
    if process.returncode == 0:
        if show_command is True:
            print(
                f"{Fore.LIGHTBLACK_EX}=>{Fore.RESET} {Fore.GREEN}Process finished sucessful.{Fore.RESET} {Fore.LIGHTBLACK_EX}{process_time_str}{Fore.RESET}"
            )
            sys.stdout.flush()
    else:
        print(
            f"{Fore.LIGHTBLACK_EX}=>{Fore.RESET} {Fore.RED}Process exited with non-zero code{Fore.RESET} {Fore.LIGHTBLACK_EX}({process.returncode}){Fore.RESET}! {Fore.LIGHTBLACK_EX}{process_time_str}{Fore.RESET}"
        )
        for name, data in [
            ("stdout", pstdout),
            ("stderr", pstderr),
        ]:
            print(show_output(name, data))
        sys.stdout.flush()
        if exit_on_failed is True:
            raise subprocess.CalledProcessError(
                process.returncode, command, output=pstdout, stderr=pstderr
            )
    return (process.returncode, pstdout.removesuffix("\n"), pstderr.removesuffix("\n"))


class CommitInfo:
    __slots__: list[str] = [
        "author_email",
        "author_name",
        "committer_email",
        "committer_name",
        "is_release",
        "msg",
        "sha",
        "short_sha",
        "time",
    ]
    sha: str
    short_sha: str
    time: str
    msg: str
    committer_name: str
    committer_email: str
    author_name: str
    author_email: str
    is_release: bool

    def __init__(
        self,
        commit_sha: str,
        commit_short_sha: str,
        commit_time: str,
        commit_msg: str,
        committer_name: str,
        committer_email: str,
        author_name: str,
        author_email: str,
        is_release: bool | None = None,
    ) -> None:
        self.sha = commit_sha
        self.short_sha = commit_short_sha
        self.time = commit_time
        self.msg = commit_msg
        self.committer_name = committer_name
        self.committer_email = committer_email
        self.author_name = author_name
        self.author_email = author_email
        self.is_release = (
            is_release
            if is_release is not None
            else ("release pmj" in commit_msg.lower())
        )

    @staticmethod
    def get_from_git(show_cmd: bool = True, cache: bool = True) -> CommitInfo:
        global cache_commit_info
        if (cache is True) and (cache_commit_info is not None):
            if show_cmd is True:
                print("Return commit_info using cache.")
            return cache_commit_info
        else:
            command_infos = {
                "commit_sha": (["git", "rev-parse", "HEAD"], None),
                "commit_short_sha": (["git", "rev-parse", "--short", "HEAD"], None),
                "commit_time": (
                    ["git", "log", "-1", "--format=%cd", "--date=iso"],
                    None,
                ),
                "commit_msg": (["git", "log", "-1", "--format=%B"], None),
                "committer_name": (["git", "log", "-1", "--format=%cn"], None),
                "committer_email": (["git", "log", "-1", "--format=%ce"], None),
                "author_name": (["git", "log", "-1", "--format=%an"], None),
                "author_email": (["git", "log", "-1", "--format=%ae"], None),
            }
            results = {}
            for key, (cmd, cwd) in command_infos.items():
                (_returncode, stdout, _stderr) = run_cmd(
                    cmd, cwd=fix_path() if cwd is None else cwd, show_command=show_cmd
                )
                results[key] = stdout
            commit_info = CommitInfo(**results, is_release=None)
            if cache is True:
                cache_commit_info = commit_info
            return commit_info


def fix_path(*p: str) -> str:
    return os.path.abspath(os.path.join(os.path.dirname(os.path.dirname(__file__)), *p))


def get_version(
    how_get: Literal["file_workspace", "file_package", "cargo"] = "cargo",
    show_cmd: bool = True,
    cache: bool = True,
) -> str:
    if (cache is True) and (cache_version.get(how_get) is not None):
        if show_cmd is True:
            print("Return version using cache.")
        return cache_version[how_get]  # ty: ignore[invalid-explicit-return]
    if how_get == "file_package" or how_get == "file_workspace":
        with open(
            fix_path("Cargo.toml"),
            "rb",
        ) as f:
            data = tomllib.load(f)
        if how_get == "file_package":
            version = str(data["package"]["version"])
        elif how_get == "file_workspace":
            version = str(data["workspace"]["package"]["version"])
    elif how_get == "cargo":
        (_returncode, stdout, _stderr) = run_cmd(
            ["cargo", "-vv", "metadata", "--format-version", "1", "--no-deps"],
            cwd=fix_path(),
            show_command=show_cmd,
        )
        metadata = json.loads(stdout)
        version = str(metadata["packages"][0]["version"])
    if cache is True and cache_version.get(how_get, "not None value") is None:
        cache_version[how_get] = version
    return version


def get_datetime() -> str:
    return datetime.datetime.now(datetime.UTC).strftime("%Y-%m-%d_%H-%M-%S")


IGNORE_GH_PAGES = fix_path("artifacts", "github-pages")
IGNORE_GH_PAGES_WITH_ARTIFACTS = fix_path(
    "artifacts", "github-pages", "pages-with-artifacts"
)


def list_files(
    path: str,
    ignores: list[str] | None = None,
) -> list[str]:
    files: list[str] = []
    for file in os.listdir(path):
        file_path = os.path.join(path, file)
        if ignores is not None and (
            file in ignores
            or os.path.relpath(file, start=fix_path()) in ignores
            or file_path in ignores
        ):
            print(f"{Fore.LIGHTBLACK_EX}ignored {file}.{Fore.RESET}")
        else:
            if os.path.isfile(file_path) is True:
                files.append(file_path)
            elif os.path.isdir(file_path) is True:
                rfiles = list_files(file_path)
                files.extend(rfiles)
            else:
                print(f"???? not file not dir: {file_path}")
    return files


if __name__ == "__main__":
    import typer

    app = typer.Typer(name="util")
    app_get = typer.Typer(name="get")
    app.add_typer(app_get)
    app_run = typer.Typer(name="run")
    app.add_typer(app_run)

    @app_run.command("cmd")
    def util_run_cmd(
        command: str,
        args: list[str] | None = None,
        project_root_cwd: bool = False,
        stream: bool = False,
    ) -> None:
        if project_root_cwd is True:
            cwd = fix_path()
        else:
            cwd = os.getcwd()
        if args is None:
            mixed_args: list[str] = []
        else:
            mixed_args = args
        run_cmd([command, *mixed_args], cwd=cwd, stream=stream)

    @app_run.command("msrv")
    def util_run_msrv() -> None:
        _ = run_cmd(
            ["cargo", "msrv", "find", "--", "--workspace"],
            cwd=fix_path(),
        )
        _ = run_cmd(
            ["cargo", "msrv", "verify", "--", "--workspace"],
            cwd=fix_path(),
        )

    @app_get.command("version")
    def util_get_version():
        print(get_version(show_cmd=False))

    @app_get.command("commit_msg")
    def util_get_commit_msg() -> None:
        commit_info = CommitInfo.get_from_git(show_cmd=False)
        print(commit_info.msg)

    @app_get.command("commit_short_sha")
    def util_get_commit_short_sha() -> None:
        commit_info = CommitInfo.get_from_git(show_cmd=False)
        print(commit_info.short_sha)

    @app_get.command("datetime")
    def util_get_datetime() -> None:
        print(get_datetime())

    @app_get.command("commit_sha")
    def util_get_commit_sha() -> None:
        commit_info = CommitInfo.get_from_git(show_cmd=False)
        print(commit_info.sha)

    app()
