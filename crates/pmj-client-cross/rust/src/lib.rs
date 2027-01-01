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

use godot::init::ExtensionLibrary;
use godot::prelude::*;

use pmj_client_core::ccore;
use pmj_shared::shared;

const MEMBER_NAME: &str = "pmj-client-cross";

#[derive(Debug)]
struct ClientCrossExtLib;

#[derive(Debug, GodotClass)]
#[class(no_init, base=Node)]
struct ClientCross {
    ccore: ccore::ClientCore,
    base: Base<Node>,
    process_delta_count: f64,
    #[cfg(any(windows, target_os = "linux"))]
    _worker: tracing_appender::non_blocking::WorkerGuard,
}

#[godot_api]
impl INode for ClientCross {
    fn process(&mut self, delta: f64) {
        if (self.process_delta_count + delta) >= 0.4 {
            self.ccore.process_task();
        } else {
            self.process_delta_count += delta;
        }
    }
}

#[godot_api]
impl ClientCross {
    #[func(rename = "PROJECT_NAME")]
    fn project_name() -> GString {
        shared::PROJECT_NAME.to_gstring()
    }
    #[func]
    fn connect_server(server_url: GString) -> Gd<Self> {
        match ccore::ClientCore::connect(server_url.to_string()) {
            Ok(ccore) => {
                #[cfg(any(windows, target_os = "linux"))]
                let worker = shared::init_tracing_fmt(MEMBER_NAME);
                Gd::from_init_fn(|base| Self {
                    ccore,
                    base,
                    process_delta_count: 0.0,
                    #[cfg(any(windows, target_os = "linux"))]
                    _worker: worker,
                })
            }
            Err(e) => {
                panic!("ccore: {}", e)
            }
        }
    }
    #[signal]
    fn game_start();
}

#[gdextension]
unsafe impl ExtensionLibrary for ClientCrossExtLib {}
