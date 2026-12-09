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

use clap::{self, Parser};
use tracing::{debug, error, info};

mod server;

const MEMBER_NAME: &str = "pmj-server-desktop";

#[derive(clap::Parser)]
#[command(
    name = "pmj-server-desktop",
    author = "TW0hank0",
    version,
    about = "positive_mahjong 伺服器 GUI"
)]
struct CliArgs {
    #[command(subcommand)]
    command: SubCmds,
}

#[derive(clap::Subcommand, Debug)]
enum SubCmds {
    Base,
    V2Better,
}

fn main() {
    let _guard = pmj_shared::shared::init_tracing_fmt(MEMBER_NAME);
    let args = CliArgs::parse();

    info!("args.command = {:?}", args.command);
    let iced_result: iced::Result = match args.command {
        SubCmds::Base => {
            todo!("unsupport yet!");
        }
        SubCmds::V2Better => server::main(),
    };
    match iced_result {
        Ok(_) => {
            debug!("iced::Result::Ok");
        }
        Err(e) => {
            error!("iced::Result::Err => {}", e);
        }
    }
}
