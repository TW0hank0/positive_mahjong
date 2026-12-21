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

import datetime
import hashlib
import json
import os
import shutil
from typing import Literal

import blake3
import mistune
import pydantic
import requests
from colorama import Fore

import util

IGNORED_PATHS: list[str] = [
    ".git",
    "__pycache__",
    "__pypy_cache__",
    ".ruff_cache",
    ".venv",
    util.fix_path("website_build", "docs"),
    util.fix_path("website_build", "files", "raw"),
    util.fix_path("website_build", "files", "tree"),
]
SKIP_PREV_ARTIFACTS: bool = True
LINK_TO_PREV_ARTIFACT: bool = True
"""Link to github release artifact url"""
GH_PAGES_BASE_URL: str = "https://tw0hank0.github.io/positive_mahjong/"
ARTIFACTS_LIST_FILENAME: str = "releases-artifacts-list.json"
ARTIFACTS_LIST_VERSION: str = "3"
"""Change when scheme change"""
TYPE_HINT_RUST_TARGETS = Literal[
    "aarch64-pc-windows-msvc",
    "x86_64-pc-windows-msvc",
    "x86_64-unknown-linux-gnu",
    "x86_64-unknown-linux-musl",
    "aarch64-unknown-linux-musl",
    "aarch64-unknown-linux-gnu",
]
TYPE_HINT_RELEASE_ARTIFACTS = dict[
    TYPE_HINT_RUST_TARGETS,
    dict[Literal["sha256", "blake3", "gh_release", "filename"], str],
]
TYPE_HINT_ARTIFACTS_LIST = dict[
    str | Literal["list_version"],
    dict[
        Literal[
            "is_released", "release_artifacts", "ci_test_artifacts", "release_name"
        ],
        bool | dict[str, str] | dict[str, dict] | str | TYPE_HINT_RELEASE_ARTIFACTS,
    ]
    | str,
]
RUST_TARGETS: list[TYPE_HINT_RUST_TARGETS] = [
    "aarch64-pc-windows-msvc",
    "x86_64-pc-windows-msvc",
    "x86_64-unknown-linux-gnu",
    "x86_64-unknown-linux-musl",
    "aarch64-unknown-linux-musl",
    "aarch64-unknown-linux-gnu",
]
FILES_PAGE_TEMPLATE = """\
<!doctype html>
<html lang="zh-TW">
    <head>
        <meta charset="UTF-8" />
        <meta
            name="viewport"
            content="width=device-width, initial-scale=1.0"
        />
        <meta
            name="description"
            content="positive_mahjong project website"
        />
        <title>positive_mahjong —— 檔案</title>
        <link rel="stylesheet" href="../style.css" />
        <link rel="icon" href="../icon.svg" />
        <link rel="shortcut icon" href="../icon.png" />
    </head>
    <body>
        <header>
            <nav>{{$VAR_NAV$}}</nav>
        </header>
        <section class="content">
            {{$DY_VAR_FILES_SUMMARY$}}
        </section>
    </body>
</html>
"""
DOWNLOAD_PAGE_TEMPLATE = """\
<!doctype html>
<html lang="zh-TW">
    <head>
        <meta charset="UTF-8" />
        <meta
            name="viewport"
            content="width=device-width, initial-scale=1.0"
        />
        <meta
            name="description"
            content="positive_mahjong project website"
        />
        <title>positive_mahjong —— 下載</title>
        <link rel="stylesheet" href="style.css" />
        <link rel="icon" href="icon.svg" />
        <link rel="shortcut icon" href="icon.png" />
    </head>
    <body>
        <header>
            <nav>{{$VAR_NAV$}}</nav>
        </header>
        <section class="content">
            <h2>穩定版 v{{$DY_VAR_VERSION$}}</h2>
            {{$DY_VAR_DOWNLOAD_LINKS$}}
        </section>
    </body>
</html>
"""

util.init()


class VarStore:
    __slots__ = ("_vars", "prefix", "suffix")

    def __init__(self, prefix: str = "{{$", suffix: str = "$}}"):
        self._vars: dict[str, str] = {}
        self.prefix = prefix
        self.suffix = suffix

    def set_var(self, key: str, value: str):
        self._vars[key] = value

    def replace(self, content: str) -> str:
        replaced_content = content
        for key, value in self._vars.items():
            mixed_var_key = self.prefix + key + self.suffix
            if mixed_var_key in replaced_content:
                replaced_content = replaced_content.replace(mixed_var_key, value)
        return replaced_content


class ArtifactList(pydantic.BaseModel):
    is_released: bool
    release_name: str
    release_artifacts: TYPE_HINT_RELEASE_ARTIFACTS = {}
    ci_tests: dict[str, TYPE_HINT_RELEASE_ARTIFACTS] = {}


def main():
    commit_info = util.CommitInfo.get_from_git()
    website_root_path = util.fix_path("website")
    nav_template_path = os.path.join(website_root_path, "nav.html.template")
    with open(nav_template_path, "r", encoding="utf-8") as f:
        nav_template_content = f.read()
    build_root = util.fix_path("website_build")
    if os.path.exists(build_root) is True:
        print(f"Path {build_root} is exists ...", end="")
        if os.path.isdir(build_root) is True:
            print("is folder ...", end="")
            shutil.rmtree(build_root)
        elif os.path.isfile(build_root) is True:
            print("is file ...", end="")
            os.remove(build_root)
        else:
            raise RuntimeError("build_root already exists and is not file or dir!")
        print("Removed")

    def copytree_ignore(src: str, names: list[str], /) -> list[str]:
        ignored_names = []
        for name in names:
            full_name = os.path.join(src, name)
            if (
                name in IGNORED_PATHS
                or full_name in IGNORED_PATHS
                or os.path.relpath(full_name, util.fix_path()) in IGNORED_PATHS
            ):
                ignored_names.append(name)
        del full_name, name
        return ignored_names

    shutil.copytree(website_root_path, build_root, ignore=copytree_ignore)
    del copytree_ignore
    links = build_artifacts_list(commit_info)
    os.mkdir(os.path.join(build_root, "files"))
    build_files_page(os.path.join(build_root, "files"), links)
    if SKIP_PREV_ARTIFACTS is False:
        build_download_page(build_root)
    process_dir(
        dir_path=build_root,
        ignored=IGNORED_PATHS,
        nav_template=nav_template_content,
        website_root_path=build_root,
        commit_info=commit_info,
    )
    copy_website_dep(build_root)


def build_download_page(build_root: str):
    dy_vars = {}
    dy_vars["VERSION"] = util.get_version()
    with open(util.fix_path("artifacts", ARTIFACTS_LIST_FILENAME), "r") as f:
        i_artifacts_list: dict[str, ArtifactList | dict] = json.load(f)
    artifacts_list = {}
    for iprev_key, iprev_value in i_artifacts_list.items():
        artifacts_list[iprev_key] = ArtifactList.model_validate_json(
            json.dumps(iprev_value)
        )
    print(f"{artifacts_list=}")
    latest_stable_version_num = next(iter(artifacts_list.keys()))
    for version_num in artifacts_list:
        if int(version_num) > int(latest_stable_version_num):
            latest_stable_version_num = version_num
    while True:
        if artifacts_list[latest_stable_version_num].is_released is True:
            break
        else:
            latest_stable_version_num = str(int(latest_stable_version_num) - 1)
            if int(latest_stable_version_num) <= 0:
                return  # happend when no release artifacts gen yet
    dl_link_template = '<a href="/files/{}" class="dl-button">{}</a>'
    dl_links = []
    for target, filename in artifacts_list[
        latest_stable_version_num
    ].release_artifacts.items():
        dl_links.append(dl_link_template.format(filename, target))
    for dy_var in list(dy_vars.keys()):
        download_page = DOWNLOAD_PAGE_TEMPLATE.replace(
            "{{$DY_VAR_" + dy_var + "$}}", dy_vars[dy_var]
        )
    with open(os.path.join(build_root, "download.html"), "r") as f:
        f.write(download_page)


def build_artifacts_list(commit_info: util.CommitInfo | None = None) -> dict[str, str]:
    version = util.get_version()
    links = {}
    # download prev
    if SKIP_PREV_ARTIFACTS is False:
        req_url = f"{GH_PAGES_BASE_URL}files/tree/artifacts/{ARTIFACTS_LIST_FILENAME}"
        print(f"{req_url=}")
        prev_artifacts_list = requests.get(req_url)
        prev_artifacts_list.raise_for_status()
        i_prev_list: TYPE_HINT_ARTIFACTS_LIST = prev_artifacts_list.json()
        del prev_artifacts_list, req_url
        prev_list = {}
        for iprev_key, iprev_value in i_prev_list.items():
            if iprev_key == "list_version":
                continue
            else:
                prev_list[iprev_key] = ArtifactList.model_validate_json(
                    json.dumps(iprev_value)
                )
        print(f"{prev_list=}")
        for release_id, arelease in prev_list.items():
            if release_id == "list_version":  # in fact: key is not exists here
                continue
            if arelease.is_released is True:
                arelease_artifcats: TYPE_HINT_RELEASE_ARTIFACTS = (
                    arelease.release_artifacts
                )
                for ara_hashes in arelease_artifcats.values():
                    # file_req_url = f"{GH_PAGES_BASE_URL}files/hash/sha256/{ara_hashes['sha256']}/file"
                    file_req_url = ara_hashes["gh_release"]
                    ara_filename = ara_hashes["filename"]
                    print(f"{file_req_url=}", end="")
                    if LINK_TO_PREV_ARTIFACT is True:
                        links[ara_filename] = file_req_url
                    else:
                        ara_file_resp = requests.get(file_req_url)
                        ara_file_resp.raise_for_status()
                        # fname_req_url = f"{GH_PAGES_BASE_URL}files/hash/sha256/{ara_hashes['sha256']}/filename.txt"
                        # print(f"{fname_req_url=}")
                        # ara_fname_resp = requests.get(fname_req_url)
                        # ara_fname_resp.raise_for_status()
                        # ara_filename = ara_fname_resp.content.decode()
                        with open(
                            util.fix_path(
                                "artifacts",
                                "history",
                                release_id,
                                "sha256",
                                ara_hashes["sha256"],
                                ara_filename,
                            )
                        ) as f:
                            shutil.copyfileobj(ara_file_resp.raw, f)
            del arelease_artifcats, ara_hashes, file_req_url, ara_file_resp
            for aca_id in arelease.ci_tests.values():
                for aca_hashes in aca_id.values():
                    req_url = f"{GH_PAGES_BASE_URL}files/hash/sha256/{aca_hashes['sha256']}/file"
                    print(f"{req_url=}")
                    ara_file_resp = requests.get(req_url)
                    del req_url
                    ara_file_resp.raise_for_status()
                    # file name
                    req_url = f"{GH_PAGES_BASE_URL}files/hash/sha256/{aca_hashes['sha256']}/filename.txt"
                    print(f"{req_url=}")
                    ara_fname_resp = requests.get(req_url)
                    del req_url
                    ara_fname_resp.raise_for_status()
                    with open(
                        util.fix_path(
                            "artifacts",
                            "history",
                            release_id,
                            "ci_test",
                            "sha256",
                            aca_hashes["sha256"],
                            ara_fname_resp.content.decode(),  # file name
                        )
                    ) as f:
                        shutil.copyfileobj(ara_file_resp.raw, f)
        ## Gen new list
        new_list = prev_list
    else:
        new_list = {
            "1": ArtifactList(
                is_released=False,
                release_name=version,
                ci_tests={},
                release_artifacts={},
            ),
        }
    # prepare file list
    files_list: TYPE_HINT_RELEASE_ARTIFACTS = {}
    dt = datetime.datetime.now(datetime.UTC).date()
    gh_release_tag = f"ci-v{util.get_version()}+{dt.month}_{dt.day}-{util.CommitInfo.get_from_git().sha}"
    del dt
    for file in util.list_files(
        util.fix_path("artifacts"),
        ignores=[
            util.fix_path("artifacts", "history"),
            util.fix_path("artifacts", ARTIFACTS_LIST_FILENAME),
        ],
    ):
        for target in RUST_TARGETS:
            if target in file:
                with open(file, "rb") as f:
                    filedata = f.read()
                gh_release_url = (
                    "https://"
                    + f"github.com/{util.OWNER_NAME}/{util.PROJECT_NAME}/releases/download/"
                    + f"{gh_release_tag}/{os.path.basename(file)}"
                )
                files_list[target] = {
                    "sha256": hashlib.sha256(filedata).hexdigest(),
                    "blake3": blake3.blake3(filedata).hexdigest(),
                    "gh_release": gh_release_url,
                    "filename": os.path.basename(file),
                }
                break
        else:
            print(f"unknown target: {file=}")
    lastest_num = max(list(new_list.keys()))
    if new_list[lastest_num].is_released is True:
        new_list[str(int(lastest_num) + 1)] = ArtifactList(
            is_released=False,
            release_name=version,
            ci_tests={},
            release_artifacts={},
        )
        lastest_num = str(int(lastest_num) + 1)
    commit_info = util.CommitInfo.get_from_git() if commit_info is None else commit_info
    if commit_info.is_release is False:
        ci_test_id = f"{commit_info.time.replace(' ', '_')}::{commit_info.sha}"
        new_list[lastest_num].ci_tests[ci_test_id] = files_list
    else:
        new_list[lastest_num].is_released = True
        new_list[lastest_num].release_artifacts = files_list
    print(f"{new_list=}")
    new_list_json = {}
    for key, value in new_list.items():
        new_list_json[key] = json.loads(value.model_dump_json(indent=4))
    new_list_json["list_version"] = ARTIFACTS_LIST_VERSION
    with open(
        util.fix_path("artifacts", ARTIFACTS_LIST_FILENAME), "w", encoding="utf-8"
    ) as f:
        json.dump(new_list_json, f, indent=4)
    return links


class FilesPageIncludeFile:
    def __init__(self, path: str, rename: str | None = None):
        self.abs_path = os.path.abspath(path)
        self.path_rel_project = os.path.relpath(os.path.abspath(path), util.fix_path())
        self.rename = rename

    def hash_sha256(self) -> str:
        with open(self.abs_path, "rb") as f:
            filehash = hashlib.sha256(data=f.read())
        return filehash.hexdigest()

    def hash_blake3(self) -> str:
        with open(self.abs_path, "rb") as f:
            filehash = blake3.blake3(f.read())
        return filehash.hexdigest()

    def raw_name(self) -> str:
        """like: path/to/file.txt -> path-_-to-file.txt"""
        return "-_-".join(
            os.path.join(
                os.path.dirname(self.path_rel_project),
                self.rename
                if self.rename is not None
                else os.path.basename(self.abs_path),
            ).split(os.path.sep)
        )


class MappingInfo(pydantic.BaseModel):
    raw: dict[str, str]
    tree: dict[str, str]
    blake3: dict[str, str]
    sha256: dict[str, str]
    uid: dict[str, dict[Literal["sha256", "blake3", "filename"], str]]  # unique id


def build_files_page(dir_path: str, links: dict[str, str]):
    include_files: list[FilesPageIncludeFile] = [
        FilesPageIncludeFile(util.fix_path("LICENSE.txt")),
        FilesPageIncludeFile(util.fix_path("README.md")),
        FilesPageIncludeFile(util.fix_path("TODO.md")),
        FilesPageIncludeFile(
            util.fix_path(
                "CHANGELOG.md",
            )
        ),
        FilesPageIncludeFile(
            util.fix_path(
                "ROADMAP.md",
            )
        ),
        FilesPageIncludeFile(
            util.fix_path(
                "auto_generated",
                "ThirdPartyLicense-Rust.html",
            )
        ),
        FilesPageIncludeFile(
            util.fix_path(
                "auto_generated",
                "ThirdPartyLicense-Rust.json",
            )
        ),
        FilesPageIncludeFile(
            util.fix_path(
                "auto_generated",
                "ThirdPartyLicense-Rust.md",
            )
        ),
    ]
    include_files.extend(
        [FilesPageIncludeFile(f) for f in util.list_files(util.fix_path("LICENSES"))]
    )
    if os.path.exists(util.fix_path("artifacts")) is True:
        include_files.extend(
            [
                FilesPageIncludeFile(f)
                for f in util.list_files(
                    util.fix_path("artifacts"),
                    ignores=[util.IGNORE_GH_PAGES, util.IGNORE_GH_PAGES_WITH_ARTIFACTS],
                )
            ]
        )
    files_summary = ""
    os.mkdir(os.path.join(dir_path, "uid"))
    mapping_info = MappingInfo(raw={}, tree={}, sha256={}, blake3={}, uid={})
    for include_file in include_files:
        uid = f"{include_file.hash_blake3()}_-_{include_file.hash_sha256()}"
        print(
            f"{Fore.CYAN}Processing{Fore.RESET} {include_file.abs_path}"
            + (
                ""
                if include_file.rename is None
                else f"{Fore.LIGHTBLACK_EX}->{Fore.RESET} {include_file.rename}"
            )
        )
        print(f"  uid {Fore.LIGHTBLACK_EX}->{Fore.RESET} {uid}")
        cto = os.path.join(dir_path, "uid", uid)
        print(f"  to {Fore.LIGHTBLACK_EX}->{Fore.RESET} {cto}")
        os.makedirs(os.path.dirname(cto), exist_ok=True)
        _ = shutil.copy2(include_file.abs_path, cto)
        files_summary += f"""
        <div class="dlable-file">
          <a href="./uid/{uid}" target="_blank" download="{os.path.basename(include_file.abs_path) if include_file.rename is None else include_file.rename}">
          {os.path.basename(include_file.abs_path) if include_file.rename is None else include_file.rename}
          </a>
        </div>"""
        b3 = include_file.hash_blake3()
        sha256 = include_file.hash_sha256()
        mapping_info.blake3[b3] = uid
        mapping_info.sha256[sha256] = uid
        mapping_info.tree[include_file.path_rel_project.replace("\\", "/")] = uid
        mapping_info.raw[include_file.raw_name()] = uid
        mapping_info.uid[uid] = {
            "sha256": sha256,
            "blake3": b3,
            "filename": os.path.basename(include_file.abs_path)
            if include_file.rename is None
            else include_file.rename,
        }
    del b3, sha256
    with open(os.path.join(dir_path, "mapping.json"), mode="w") as f:
        _ = f.write(mapping_info.model_dump_json(indent=4))
    files_summary += "<hr />"
    for filename, url in links.items():
        print(f"Processing link. {filename=} {url=}")
        files_summary += f"""
        <div class="dlable-file">
          <a href="{url}" target="_blank" download>
          {filename}
          </a>
        </div>"""
    replaced_template = FILES_PAGE_TEMPLATE.replace(
        "{{$DY_VAR_FILES_SUMMARY$}}", files_summary
    )
    with open(os.path.join(dir_path, "index.html"), "w", encoding="utf-8") as f:
        _ = f.write(replaced_template)


def process_dir(
    dir_path: str,
    ignored: list[str],
    nav_template: str,
    website_root_path: str,
    commit_info: util.CommitInfo | None = None,
):
    for dir in os.listdir(dir_path):
        full_dir_path = os.path.join(dir_path, dir)
        if (
            dir in ignored
            or full_dir_path in ignored
            or os.path.relpath(full_dir_path, util.fix_path()) in ignored
        ):
            continue
        else:
            if os.path.isfile(full_dir_path) is True:
                if dir.endswith(".html") is True:
                    print(
                        f"{Fore.CYAN}Found{Fore.RESET} html file `{full_dir_path}` processing...",
                        end="",
                    )
                    with open(full_dir_path, "r", encoding="utf-8") as f:
                        orig_content = f.read()
                    new_content = replace_var(
                        full_dir_path,
                        nav_template,
                        website_root_path,
                        commit_info=commit_info,
                    )
                    if new_content != orig_content:
                        with open(full_dir_path, "w", encoding="utf-8") as f:
                            _ = f.write(new_content)
                        print(f"{Fore.GREEN}Wrote{Fore.RESET}.")
                    else:
                        print("Finished.")
            elif os.path.isdir(full_dir_path) is True:
                process_dir(
                    dir_path=full_dir_path,
                    ignored=ignored,
                    nav_template=nav_template,
                    website_root_path=website_root_path,
                    commit_info=commit_info,
                )
            else:
                print(f"???: isfile=False, isdir=False, {dir=}")


def replace_var(
    replace_html_path: str,
    nav_template: str,
    website_root_path: str,
    commit_info: util.CommitInfo | None = None,
) -> str:
    template_vars = VarStore()
    template_vars.set_var(
        "VAR_ROOT_DIR",
        os.path.relpath(website_root_path, os.path.dirname(replace_html_path)),
    )
    replaced_template = template_vars.replace(nav_template)
    html_vars = VarStore()
    html_vars.set_var("VAR_NAV", replaced_template)
    with open(
        util.fix_path("LICENSE.txt"),
        "r",
        encoding="utf-8",
    ) as f:
        license_text = f.read()
    html_vars.set_var("VAR_LICENSE", license_text)
    html_fixed_contents = [
        (
            "<https://fsf.org/>",
            '<a href="https://fsf.org/" target="_blank">&lt;https://fsf.org/&gt;</a>',
        ),
        (
            """<one line to give the program's name and a brief idea of what it does.>
    Copyright (C) <year>  <name of author>""",
            """&lt;one line to give the program&apos;s name and a brief idea of what it does.&gt;
    Copyright (C) &lt;year&gt;  &lt;name of author&gt;""",
        ),
        (
            "<https://www.gnu.org/licenses/>",
            '<a href="https://www.gnu.org/licenses/" target="_blank">&lt;https://www.gnu.org/licenses/&gt;</a>',
        ),
    ]
    fixed_license = license_text
    for orig, replacement in html_fixed_contents:
        fixed_license = fixed_license.replace(orig, replacement)
    html_vars.set_var("VAR_FIXED_LICENSE", fixed_license)
    with open(
        util.fix_path(
            "auto_generated",
            "ThirdPartyLicense-Rust.md",
        ),
        "r",
        encoding="utf-8",
    ) as f:
        third_party_license = f.read()
    html_vars.set_var("VAR_THIRD_PARTY_LICENSE_RUST_MD", third_party_license)
    html_vars.set_var(
        "VAR_THIRD_PARTY_LICENSE_RUST_MD_TO_HTML",
        str(mistune.html(third_party_license)),
    )
    del third_party_license
    commit_info = util.CommitInfo.get_from_git() if commit_info is None else commit_info
    html_vars.set_var("VAR_COMMIT_SHA", commit_info.sha)
    html_vars.set_var("VAR_COMMIT_SHORT_SHA", commit_info.short_sha)
    html_vars.set_var("VAR_COMMIT_TIME", commit_info.time)
    html_vars.set_var("VAR_COMMIT_MSG", commit_info.msg)
    html_vars.set_var(
        "VAR_COMMIT_MSG_PREFER_HTML",
        str(mistune.html(commit_info.msg.replace("<", "\\<").replace(">", "\\>"))),
    )
    html_vars.set_var("VAR_COMMIT_COMMITTER_NAME", commit_info.committer_name)
    html_vars.set_var("VAR_COMMIT_COMMITTER_EMAIL", commit_info.committer_email)
    html_vars.set_var("VAR_COMMIT_AUTHOR_NAME", commit_info.author_name)
    html_vars.set_var("VAR_COMMIT_AUTHOR_EMAIL", commit_info.author_email)
    del commit_info
    # read and replace
    with open(replace_html_path, "r", encoding="utf-8") as f:
        html_file_content = f.read()
    new_html_content = html_vars.replace(html_file_content)
    return new_html_content


def copy_website_dep(build_root: str):
    if (
        os.path.exists(
            util.fix_path("docs", "src", "license", "ThirdPartyLicense-Rust.md")
        )
        is True
    ):
        os.remove(util.fix_path("docs", "src", "license", "ThirdPartyLicense-Rust.md"))
        print(
            f"Removed {util.fix_path('docs', 'src', 'license', 'ThirdPartyLicense-Rust.md')}"
        )
    print(
        f"Copied to {shutil.copy2(util.fix_path('auto_generated', 'ThirdPartyLicense-Rust.md'), util.fix_path('docs', 'src', 'license'))}"
    )
    _ = util.run_cmd(["mdbook", "build"], cwd=util.fix_path("docs"))
    if os.path.exists(os.path.join(build_root, "docs")) is True:
        shutil.rmtree(os.path.join(build_root, "docs"))
    _ = shutil.copytree(
        util.fix_path("docs", "book"),
        os.path.join(build_root, "docs"),
    )
    _ = shutil.copy2(
        util.fix_path("assets", "icon", "icon.png"),
        os.path.join(build_root, "icon.png"),
    )
    _ = shutil.copy2(
        util.fix_path("assets", "icon", "icon.svg"),
        os.path.join(build_root, "icon.svg"),
    )


if __name__ == "__main__":
    main()
