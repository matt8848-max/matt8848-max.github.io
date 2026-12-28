//! 本地游戏卡片编辑器。
//!
//! 在 `127.0.0.1` 上起一个小 HTTP 服务：浏览器里用表单改 `games/<id>/card.toml`，
//! 右侧实时预览（直接复用站点构建脚本的卡片模板与样式，所见即线上）。
//!
//! 用法：
//! ```text
//! cargo run --manifest-path tools/gamecard-editor/Cargo.toml -- [--games-dir games] [--port 8787]
//! ```

// 与站点共享同一份数据模型与卡片模板：`webpage/build/*.rs` 是给 `#[path]` 复用的纯逻辑
// （站点构建脚本、测试、本编辑器三方共用，改一处即同步）。这里只用得到其中一部分，
// 其余函数在站点构建脚本里使用，故在此放行「未使用」告警。
#[path = "../../../webpage/build/data.rs"]
#[allow(dead_code)]
mod data;
// 长文本的 Markdown 渲染（卡片预览与站点共用同一份实现）
#[path = "../../../webpage/build/markdown.rs"]
mod markdown;
#[path = "../../../webpage/build/util.rs"]
#[allow(dead_code)]
mod util;

mod form;
mod server;
mod store;

use std::path::PathBuf;

/// 默认的 games 目录：相对当前工作目录，即「在仓库根直接运行」时就是 `games`。
const DEFAULT_GAMES_DIR: &str = "games";

/// 默认端口：挑一个高位端口，避免和常见开发端口打架。
const DEFAULT_PORT: u16 = 8787;

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let mut games_dir = PathBuf::from(DEFAULT_GAMES_DIR);
    let mut port = DEFAULT_PORT;

    // 极简参数解析：本地小工具没必要为此引入 clap
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--games-dir" => {
                if let Some(value) = args.next() {
                    games_dir = PathBuf::from(value);
                }
            }
            "--port" => {
                let value = args.next().unwrap_or_default();
                match value.parse::<u16>() {
                    Ok(parsed) => port = parsed,
                    Err(_) => fail(&format!("--port 需要是 0-65535 的数字，收到：{value:?}")),
                }
            }
            "--help" | "-h" => {
                println!("用法：gamecard-editor [--games-dir <目录>] [--port <端口>]");
                return;
            }
            other => fail(&format!("未知参数：{other}（--help 查看用法）")),
        }
    }

    if !games_dir.is_dir() {
        fail(&format!(
            "找不到游戏目录 {}：请在仓库根目录运行，或用 --games-dir 指定",
            games_dir.display()
        ));
    }

    if let Err(err) = server::serve(games_dir, port) {
        fail(&err);
    }
}

/// 启动阶段的致命错误：直接打到 stderr 并退出（此时日志系统还没必要接管）。
fn fail(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(2);
}
