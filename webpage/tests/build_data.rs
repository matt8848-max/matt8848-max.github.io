//! `build/data.rs`（数据模型、TOML 读取、构建期排序）与 `build/tags.rs`（标签清单）的集成测试。
//!
//! 与旧前端 `src/data.rs` / `src/tags.rs` 的测试对应：运行期「是否显示」（关键字 /
//! 标签 OR 筛选）已迁到 TypeScript（`ts/filter.test.ts`），这里保留**排序**、
//! **meta 行拼接**与**标签不变量**的检查。

#[path = "../build/data.rs"]
mod data;
#[path = "../build/tags.rs"]
mod tags;

use std::path::{Path, PathBuf};

use data::{BookEntry, GameEntry, ProjectEntry};

/// 仓库根目录（`webpage/` 的上一级）。
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("repo root")
        .to_path_buf()
}

/// 构造一条测试用书籍（只关心名称）。
fn book(name: &str) -> BookEntry {
    BookEntry {
        name: name.to_string(),
        path: format!("{name}.md"),
        intro: String::new(),
        id: None,
    }
}

/// 构造一条测试用项目（只关心名称）。
fn project(name: &str) -> ProjectEntry {
    ProjectEntry {
        name: name.to_string(),
        purpose: String::new(),
        url: String::new(),
    }
}

/// 构造一条测试用游戏（只关心名称与发行日期）。
fn game(name: &str, release_date: &str) -> GameEntry {
    GameEntry {
        name: name.to_string(),
        platform: String::new(),
        status: String::new(),
        score: None,
        release_date: release_date.to_string(),
        rating: String::new(),
        tags: Vec::new(),
        review: String::new(),
    }
}

/// 构造一条只带 platform / status 的测试游戏，其余字段留空。
fn game_with(platform: &str, status: &str) -> GameEntry {
    let mut entry = game("测试游戏", "");
    entry.platform = platform.to_string();
    entry.status = status.to_string();
    entry
}

/// 书籍结果应按书名的 Rust 字符串序（UTF-8 字节序）升序排列。
///
/// `'R'`(U+0052) < `'算'`(U+7B97)；同为 `Rust ` 前缀时 `'实'`(U+5B9E) < `'程'`(U+7A0B)。
#[test]
fn test_sort_books_should_sort_by_name() {
    let mut books = vec![book("Rust 程序设计"), book("算法"), book("Rust 实战")];
    data::sort_books(&mut books);
    let names: Vec<&str> = books.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, vec!["Rust 实战", "Rust 程序设计", "算法"]);
}

/// 游戏应先按发行日期升序；日期相同时再按名称（Rust 字符串序）升序。
#[test]
fn test_sort_games_should_sort_by_release_date_then_name() {
    let mut games = vec![
        game("Celeste", "2018-01-25"),
        game("Rhythm Heaven", "2008-07-31"),
        // 与 Celeste 同发行日，用于验证「日期相同再按名称」的次级排序
        game("混合类型", "2018-01-25"),
    ];
    data::sort_games(&mut games);
    let names: Vec<&str> = games.iter().map(|g| g.name.as_str()).collect();
    // Rhythm Heaven(2008) 最早；Celeste 与「混合类型」同为 2018-01-25，
    // 按名称 `'C'`(U+0043) < `'混'`(U+6DF7) 排序
    assert_eq!(names, vec!["Rhythm Heaven", "Celeste", "混合类型"]);
}

/// 项目结果应按名称的 Rust 字符串序（UTF-8 字节序）升序排列。
///
/// `'L'`(U+004C) < `'简'`(U+7B80) < `'记'`(U+8BB0)。
#[test]
fn test_sort_projects_should_sort_by_name() {
    let mut projects = vec![
        project("Ledger App"),
        project("记账工具"),
        project("简历管理工具"),
    ];
    data::sort_projects(&mut projects);
    let names: Vec<&str> = projects.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, vec!["Ledger App", "简历管理工具", "记账工具"]);
}

/// 两个字段都非空时，meta 行应以 ` · ` 连接。
#[test]
fn test_game_meta_should_join_present_fields() {
    assert_eq!(
        game_with("PC", "已通关").meta_line().as_deref(),
        Some("PC · 已通关")
    );
}

/// 缺失的字段应被跳过，不产生多余分隔符。
#[test]
fn test_game_meta_should_skip_empty_fields() {
    assert_eq!(game_with("PC", "").meta_line().as_deref(), Some("PC"));
    assert_eq!(
        game_with("", "已通关").meta_line().as_deref(),
        Some("已通关")
    );
}

/// 全部字段都为空时应返回 `None`，让页面整行不渲染。
#[test]
fn test_game_meta_should_be_none_when_all_empty() {
    assert_eq!(game_with("", "").meta_line(), None);
}

/// 发行日期（ISO 文本）与评级（文字）也应并入 meta 行。
#[test]
fn test_game_meta_should_include_release_date_and_rating() {
    let mut entry = game_with("PC", "已通关");
    entry.release_date = "2000-09-28".to_string();
    entry.rating = "PEGI 12".to_string();
    assert_eq!(
        entry.meta_line().as_deref(),
        Some("PC · 已通关 · 2000-09-28 · PEGI 12")
    );
}

/// 标签数量与唯一性：恰好 8 个，且英文原名两两互不重复。
#[test]
fn test_game_tags_should_be_unique() {
    assert_eq!(tags::GAME_TAGS.len(), 8, "标签分类应锁定为 8 个");
    for (i, tag) in tags::GAME_TAGS.iter().enumerate() {
        let duplicated = tags::GAME_TAGS
            .iter()
            .skip(i + 1)
            .any(|other| other.name == tag.name);
        assert!(!duplicated, "标签「{}」重复登记", tag.name);
    }
}

/// 每个游戏文件里出现的标签都必须来自本清单。
///
/// 若某个 `games/<id>.toml` 写了清单外的标签，`cargo test` 会直接失败。
#[test]
fn test_game_tags_should_cover_all_games() {
    let mut warnings = Vec::new();
    let games = data::load_games(&repo_root().join("games"), &mut warnings);
    assert!(warnings.is_empty(), "读取 games/ 出现告警：{warnings:?}");
    assert!(!games.is_empty(), "games/ 下应至少有一个游戏条目");

    for game in &games {
        for tag in &game.tags {
            assert!(
                tags::GAME_TAGS.iter().any(|known| known.name == tag),
                "游戏「{}」使用了未登记的标签：{tag}",
                game.name
            );
        }
    }
}

/// 不变量：每个游戏都至少带一个标签（无标签游戏在筛选中永远不可见）。
#[test]
fn test_games_should_all_have_at_least_one_tag() {
    let mut warnings = Vec::new();
    let games = data::load_games(&repo_root().join("games"), &mut warnings);

    for game in &games {
        assert!(
            !game.tags.is_empty(),
            "游戏「{}」没有任何标签；理论上不应存在无标签游戏",
            game.name
        );
    }
}

/// 书籍清单能正常读取（`books/manifest.toml` 里的 `[[book]]` 非空且路径必填）。
#[test]
fn test_load_manifest_should_read_books_manifest() {
    let mut warnings = Vec::new();
    let manifest = data::load_manifest(
        &repo_root().join("books").join("manifest.toml"),
        &mut warnings,
    );
    assert!(warnings.is_empty(), "读取清单出现告警：{warnings:?}");
    assert!(
        !manifest.book.is_empty(),
        "books/manifest.toml 应有书籍条目"
    );
    // 读一遍各字段：名称非空、路径非空、简介 / id 可为空
    for entry in &manifest.book {
        assert!(!entry.name.is_empty(), "书名不应为空");
        assert!(!entry.path.is_empty(), "书路径不应为空");
        let _ = (&entry.intro, &entry.id);
    }
}

/// 项目词条能正常读取（`projects/*.toml` 非空，且字段被完整解析）。
#[test]
fn test_load_projects_should_read_projects_dir() {
    let mut warnings = Vec::new();
    let projects = data::load_projects(&repo_root().join("projects"), &mut warnings);
    assert!(warnings.is_empty(), "读取 projects/ 出现告警：{warnings:?}");
    assert!(!projects.is_empty(), "projects/ 下应至少有一个项目词条");
    for project in &projects {
        assert!(!project.name.is_empty(), "项目名不应为空");
        // purpose / url 允许为空，这里读一遍各字段确认已被解析出来
        let _ = (&project.purpose, &project.url);
    }
}

/// 一条完整的游戏 TOML 应被解析出全部字段（含 score / review）。
#[test]
fn test_load_games_should_read_all_fields() {
    let dir = std::env::temp_dir().join(format!("webpage-build-data-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("sample.toml");
    std::fs::write(
        &file,
        r#"
name = "Sample Game"
platform = "PC"
status = "已通关"
score = 8.5
release_date = "2020-01-02"
rating = "PEGI 12"
tags = ["Rhythm Games"]
review = "很好玩"
"#,
    )
    .unwrap();

    let mut warnings = Vec::new();
    let games = data::load_games(&dir, &mut warnings);
    let _ = std::fs::remove_dir_all(&dir);

    assert!(warnings.is_empty(), "解析临时 TOML 出现告警：{warnings:?}");
    assert_eq!(games.len(), 1);
    let game = &games[0];
    assert_eq!(game.name, "Sample Game");
    assert_eq!(game.platform, "PC");
    assert_eq!(game.status, "已通关");
    assert_eq!(game.score, Some(8.5));
    assert_eq!(game.release_date, "2020-01-02");
    assert_eq!(game.rating, "PEGI 12");
    assert_eq!(game.tags, vec!["Rhythm Games".to_string()]);
    assert_eq!(game.review, "很好玩");
}
