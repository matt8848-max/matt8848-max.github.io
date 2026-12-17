//! 构建期数据模型：解析内容源（`books/`、`mdbooks/`、`games/`、`projects/`）的 TOML，
//! 并在构建期完成排序（原先前端运行期的 `src/data.rs` 检索逻辑已拆掉：
//! 「是否显示」由 `ts/filter.ts` 负责，排序则在这里一次完成，页面直接按序输出）。
//!
//! 供 `build.rs` 与集成测试（`tests/build_data.rs`）通过 `#[path]` 共用。

use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::Deserialize;

/// 书籍清单中的一个条目（`books/manifest.toml` 与 `mdbooks/manifest.toml` 的 `[[book]]`）。
#[derive(Debug, Deserialize)]
pub struct BookEntry {
    /// 展示名称
    pub name: String,
    /// 相对清单所在目录的路径（Markdown 文件或 mdbook 工程目录）
    pub path: String,
    /// 简介
    pub intro: String,
    /// 可选的 URL 短名（ASCII）；缺省时由 `path` 推导
    #[serde(default)]
    pub id: Option<String>,
}

/// 书籍清单文件。
#[derive(Debug, Default, Deserialize)]
pub struct Manifest {
    #[serde(default)]
    pub book: Vec<BookEntry>,
}

/// `games/` 下的单个游戏评价文件（一个游戏一个文件）。
#[derive(Debug, Deserialize)]
pub struct GameEntry {
    /// 游戏名称
    pub name: String,
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub status: String,
    /// 评分（10 分制）
    #[serde(default)]
    pub score: Option<f64>,
    /// 发行日期（ISO `YYYY-MM-DD`）
    #[serde(default)]
    pub release_date: String,
    /// 评级（文字，如 `PEGI 12`；可存 ESRB 等其它体系）
    #[serde(default)]
    pub rating: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub review: String,
}

impl GameEntry {
    /// 拼接游戏条目的 meta 行文案：把非空的 `platform` / `status` / `release_date` / `rating`
    /// 用 ` · ` 连接。全部为空时返回 `None`，页面据此整行不渲染。
    pub fn meta_line(&self) -> Option<String> {
        let parts: Vec<&str> = [
            self.platform.as_str(),
            self.status.as_str(),
            self.release_date.as_str(),
            self.rating.as_str(),
        ]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect();
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" · "))
        }
    }
}

/// `projects/` 下的单个项目词条（一个项目一个文件）。
#[derive(Debug, Deserialize)]
pub struct ProjectEntry {
    /// 项目名称
    pub name: String,
    /// 项目用途 / 简介
    #[serde(default)]
    pub purpose: String,
    /// 项目地址；可为空（为空表示不公开）
    #[serde(default)]
    pub url: String,
}

/// 读取并解析书籍清单；文件缺失时返回空清单，解析失败时记入 `warnings` 并返回空清单。
///
/// 与旧实现一致：单本书缺失/解析失败只告警，不中断整个站点构建。
pub fn load_manifest(path: &Path, warnings: &mut Vec<String>) -> Manifest {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(_) => return Manifest::default(),
    };
    match toml::from_str::<Manifest>(&text) {
        Ok(manifest) => manifest,
        Err(err) => {
            warnings.push(format!("解析 {} 失败：{err}", path.display()));
            Manifest::default()
        }
    }
}

/// 读取目录下所有 TOML 条目文件（按文件名排序，保证构建结果可复现）。
fn load_toml_dir<T: DeserializeOwned>(dir: &Path, warnings: &mut Vec<String>) -> Vec<T> {
    let mut items = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return items;
    };

    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| is_toml_file(path))
        .collect();
    paths.sort();

    for path in paths {
        match std::fs::read_to_string(&path) {
            Ok(text) => match toml::from_str::<T>(&text) {
                Ok(item) => items.push(item),
                Err(err) => warnings.push(format!("解析 {} 失败：{err}", path.display())),
            },
            Err(err) => warnings.push(format!("读取 {} 失败：{err}", path.display())),
        }
    }

    items
}

/// 读取 `games/` 下所有游戏 `.toml` 并解析为游戏条目。
pub fn load_games(games_dir: &Path, warnings: &mut Vec<String>) -> Vec<GameEntry> {
    load_toml_dir(games_dir, warnings)
}

/// 读取 `projects/` 下所有项目 `.toml` 并解析为项目词条。
///
/// 运行期还会按名称排序（见 [`sort_projects`]），这里保持稳定的读入顺序只为构建可复现。
pub fn load_projects(projects_dir: &Path, warnings: &mut Vec<String>) -> Vec<ProjectEntry> {
    load_toml_dir(projects_dir, warnings)
}

/// 判断路径是否为 TOML 条目文件：扩展名为 `.toml`。
fn is_toml_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("toml"))
}

/// 书籍按书名升序（Rust 字符串序，即 UTF-8 字节序）——与旧 `search_books` 的排序一致。
pub fn sort_books(books: &mut [BookEntry]) {
    books.sort_by(|a, b| a.name.cmp(&b.name));
}

/// 游戏按「发行日期 → 名称」升序（Rust 字符串序；日期为 ISO `YYYY-MM-DD`，字符串序即时间序）。
///
/// 与旧 `filter_games` 的 `sort_by_key(|game| (game.release_date, game.name))` 一致。
pub fn sort_games(games: &mut [GameEntry]) {
    games.sort_by(|a, b| {
        (a.release_date.as_str(), a.name.as_str()).cmp(&(b.release_date.as_str(), b.name.as_str()))
    });
}

/// 项目按名称升序（Rust 字符串序）——与旧 `search_projects` 的排序一致。
pub fn sort_projects(projects: &mut [ProjectEntry]) {
    projects.sort_by(|a, b| a.name.cmp(&b.name));
}
