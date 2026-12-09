// SPDX-License-Identifier: AGPL-3.0-only
// 版權所有 (C) 2026 TW0hank0
//
// 本檔案屬於 positive_mahjong 專案的一部分。
// 專案儲存庫：https://gitlab.com/TW0hank0/positive_mahjong
//
// 本程式為自由軟體：您可以根據自由軟體基金會發佈的 GNU Affero 通用公共授權條款
// 第 3 版（僅此版本）重新發佈及/或修改本程式。
//
// 本程式的發佈是希望它能發揮功用，但不提供任何擔保；
// 甚至沒有隱含的適銷性或特定目的適用性擔保。詳見 GNU Affero 通用公共授權條款。
//
// 您應該已經收到一份 GNU Affero 通用公共授權條款副本。
// 如果沒有，請參見 <https://www.gnu.org/licenses/>。

use std::{
    env,
    env::consts::EXE_SUFFIX,
    fs,
    io::{Read, Write},
    path,
};

const ENABLE_DESKTOP_ZIP: bool = true;
const INCLUDE_FILES: [&str; 2] = ["pmj-client-desktop", "pmj-server-desktop"];
pub const PROJECT_VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    println!("rerun-if-changed=**/crates/**");
    println!("rerun-if-changed=**/target/**");
    println!("rerun-if-changed=Cargo.toml");
    println!("rerun-if-changed=Cargo.lock");
    let out_file = path::PathBuf::from(env::var("OUT_DIR").unwrap()).join("inst-stored.zip");
    let mut target_dir = path::PathBuf::from(env::var("OUT_DIR").unwrap());
    loop {
        if target_dir.file_name().unwrap() == "build" {
            target_dir = target_dir.parent().unwrap().to_path_buf();
            break;
        } else {
            target_dir = target_dir.parent().unwrap().to_path_buf();
        }
    }
    if ENABLE_DESKTOP_ZIP {
        let project_dir = target_dir.parent().unwrap()// project/target/release
            .parent().unwrap() // project/target
            .parent().unwrap() // project
        ;
        let target_triple = env::var("TARGET").unwrap();
        let desktop_zip_name_prefix = format!("positive_mahjong-desktop-v{}", PROJECT_VERSION);
        let desktop_zip_name_suffix = format!("-{}.zip", target_triple);
        /* let desktop_zip_name = desktop_zip_name_template
        .replace("{version}", PROJECT_VERSION)
        .replace("{target}", &target_triple); */
        for entry_r in fs::read_dir(project_dir).unwrap() {
            let entry = entry_r.unwrap();
            let filename = entry.file_name().into_string().unwrap();
            if filename.contains(&desktop_zip_name_prefix)
                && filename.contains(&desktop_zip_name_suffix)
            {
                fs::copy(entry.path(), &out_file).ok();
                println!(
                    "Desktop Zip file copied from `{}` to `{}`",
                    entry.path().display(),
                    out_file.display()
                );
                return;
            }
        }
    }
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .read(true)
        .open(out_file.clone())
        .unwrap();
    let mut zip = zip::ZipWriter::new(file);
    for file in INCLUDE_FILES {
        let fullpath = target_dir.join(format!("{}{}", file, EXE_SUFFIX));
        if fs::exists(fullpath.clone()).unwrap_or(false) {
            zip.start_file(
                fullpath.file_name().unwrap().display(),
                zip::write::FileOptions::DEFAULT.compression_method(zip::CompressionMethod::Stored),
            )
            .unwrap();
            let mut f = fs::File::open(fullpath).unwrap();
            let mut buffer = Vec::new();
            f.read_to_end(&mut buffer).ok();
            zip.write_all(&buffer).ok();
        } else {
            println!("Skip file: {}", fullpath.display())
        }
    }
    zip.finish().unwrap();
    println!("Zip file wrote: {}", out_file.clone().display());
}
