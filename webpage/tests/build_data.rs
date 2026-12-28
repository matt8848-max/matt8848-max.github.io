//! `build/data.rs`（数据模型、TOML 读取、构建期排序）的集成测试。
//!
//! 运行期「是否显示」（关键字 / facet 筛选）已迁到 TypeScript（`ts/filter.test.ts`），
//! 这里覆盖**排序**、**折叠态文案拼接**、**hours_band 解析**与**游戏卡片读取的不变量**。

#[path = "../build/data.rs"]
mod data;

use std::path::{Path, PathBuf};

use data::{
    BookEntry, GameEntry, HoursBand, HoursBandValue, PlayStatus, Priority, ProjectEntry, RoleFit,
};

/// 仓库根目录（`webpage/` 的上一级）。
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("repo root")
        .to_path_buf()
}

/// 唯一的临时目录（进程号 + 名称）；先清空再建，避免上次残留影响断言。
fn temp_dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("webpage-build-data-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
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

/// 构造一条测试用游戏卡片：只填名称与 id，其余字段留空（对应保守迁移后的最小卡片）。
fn game(name: &str) -> GameEntry {
    GameEntry {
        id: format!("id-{name}"),
        name: name.to_string(),
        ..GameEntry::default()
    }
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

/// 游戏排序：`priority` → `role_fit`（取最靠前的岗位，未填排最后）→ `hours_band`
/// （时长多的在前，未填排最后）→ `name`。
#[test]
fn test_sort_games_should_sort_by_priority_role_hours_then_name() {
    let mut cover_no_role = game("覆盖-无岗位");
    cover_no_role.priority = Priority::Cover;

    let mut cover_role = game("覆盖-有岗位");
    cover_role.priority = Priority::Cover;
    cover_role.role_fit = vec![RoleFit::Level];

    let mut extra = game("补充案例");
    extra.priority = Priority::Extra;

    let mut main = game("主拆解");
    main.priority = Priority::Main;

    let mut same_role_short = game("同岗位-短时长");
    same_role_short.priority = Priority::Extra;
    same_role_short.role_fit = vec![RoleFit::System];
    same_role_short.hours_band = Some(HoursBandValue {
        band: HoursBand::Under20,
        estimated: false,
    });

    let mut same_role_long = game("同岗位-长时长");
    same_role_long.priority = Priority::Extra;
    same_role_long.role_fit = vec![RoleFit::System];
    same_role_long.hours_band = Some(HoursBandValue {
        band: HoursBand::Over500,
        estimated: false,
    });

    let mut games = vec![
        cover_no_role,
        cover_role,
        extra,
        main,
        same_role_short,
        same_role_long,
    ];
    data::sort_games(&mut games);
    let names: Vec<&str> = games.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "主拆解",
            "同岗位-长时长",
            "同岗位-短时长",
            "补充案例",
            "覆盖-有岗位",
            "覆盖-无岗位",
        ]
    );
}

/// 评分不参与排序：10 分的覆盖项仍然排在 1 分的主拆解后面。
#[test]
fn test_sort_games_should_ignore_score() {
    let mut main_low = game("主拆解-低分");
    main_low.priority = Priority::Main;
    main_low.score = Some(1.0);

    let mut cover_high = game("覆盖-高分");
    cover_high.priority = Priority::Cover;
    cover_high.score = Some(10.0);

    let mut games = vec![cover_high, main_low];
    data::sort_games(&mut games);
    assert_eq!(games[0].name, "主拆解-低分");
}

/// 折叠态一行：岗位 · 状态 · 时长 · 完成度，空项跳过。
#[test]
fn test_game_folded_meta_should_join_present_fields() {
    let mut entry = game("群星");
    entry.role_fit = vec![RoleFit::System, RoleFit::Level];
    entry.play_status = Some(PlayStatus::Ongoing);
    entry.hours_band = Some(HoursBandValue {
        band: HoursBand::Over500,
        estimated: true,
    });
    entry.completion = "主线通关".to_string();
    assert_eq!(
        entry.folded_meta().as_deref(),
        Some("系统/数值/技术策划、关卡/战斗 · 进行中 · 500h+（估） · 主线通关")
    );
}

/// 只有部分字段时不应出现多余的分隔符。
#[test]
fn test_game_folded_meta_should_skip_empty_fields() {
    let mut entry = game("极简卡片");
    entry.play_status = Some(PlayStatus::Tasted);
    assert_eq!(entry.folded_meta().as_deref(), Some("浅尝"));
}

/// 全空时返回 `None`，页面据此整行不渲染（保守迁移的卡片就可能这样）。
#[test]
fn test_game_folded_meta_should_be_none_when_all_empty() {
    assert_eq!(game("空卡片").folded_meta(), None);
}

/// 四档时长都能解析，且各种连字符写法等价（手写 TOML 常把 en dash 打成 `-`）。
#[test]
fn test_parse_hours_band_should_accept_every_band_and_dash() {
    let cases = [
        ("<20h", HoursBand::Under20),
        ("20–100h", HoursBand::From20To100),
        ("20-100h", HoursBand::From20To100),
        ("100–500h", HoursBand::From100To500),
        ("500h+", HoursBand::Over500),
    ];
    for (raw, expected) in cases {
        let parsed = data::parse_hours_band(raw).expect("应能解析");
        assert_eq!(parsed.band, expected, "解析 {raw} 的档位不对");
        assert!(!parsed.estimated, "{raw} 不该被标成估算");
    }
}

/// `（估）` 后缀：档位照常解析，同时标记为估算（页面显示成「500h+（估）」）。
#[test]
fn test_parse_hours_band_should_mark_estimated_suffix() {
    let full_width = data::parse_hours_band("500h+（估）").expect("应能解析");
    assert_eq!(full_width.band, HoursBand::Over500);
    assert!(full_width.estimated);

    let half_width = data::parse_hours_band("20-100h(估)").expect("应能解析");
    assert_eq!(half_width.band, HoursBand::From20To100);
    assert!(half_width.estimated);
}

/// 非法档位必须报错，错误信息要带字段名与合法取值，方便手写 TOML 时对照改。
#[test]
fn test_parse_hours_band_should_reject_unknown_values() {
    for raw in ["", "很多小时", "100h", "20~100h", "估"] {
        let err = data::parse_hours_band(raw).expect_err("应报错");
        assert!(err.contains("hours_band"), "错误信息应指明字段：{err}");
    }
}

/// 优先级为「覆盖列表」时自动按覆盖项处理（弱化、不展开），不要求显式写 `cover_only`。
#[test]
fn test_game_should_be_cover_only_by_priority_or_flag() {
    let mut cover = game("覆盖项");
    cover.priority = Priority::Cover;
    assert!(cover.is_cover_only());

    let mut main = game("主拆解");
    main.priority = Priority::Main;
    assert!(!main.is_cover_only());

    let mut main_flag = game("主拆解但标覆盖");
    main_flag.priority = Priority::Main;
    main_flag.cover_only = true;
    assert!(main_flag.is_cover_only());
}

/// 目录布局：`games/<id>/card.toml`，`<id>` 由目录名注入；根目录下的文档不参与读取。
#[test]
fn test_load_games_should_read_card_toml_and_inject_id() {
    let dir = temp_dir("games-load");
    let game_dir = dir.join("sample-game");
    std::fs::create_dir_all(&game_dir).unwrap();
    std::fs::write(
        game_dir.join("card.toml"),
        r#"
name = "示例游戏"
name_en = "Sample Game"
platform = "PC"
year = 2016
mechanism_tags = ["复杂系统耦合", "资源循环"]
role_fit = ["系统/数值/技术策划"]
priority = "主拆解"
play_status = "进行中"
hours_band = "500h+（估）"
completion = "主线通关"
difficulty_mode = "普通"
score = 9.5
one_line_observation = "观察"
limitation = "限制"
notes = "长文\n\n- 一\n- 二"
honesty_note = "仅玩 mod 未制作"
evidence_links = ["成就截图|img/a.png"]
has_breakdown = true
interview_points = ["点1", "点2", "点3"]
cover_only = false
cover = "cover.jpg"
"#,
    )
    .unwrap();
    // 根目录下的文档不该被当成游戏目录
    std::fs::write(dir.join("README.md"), "# 说明").unwrap();

    let mut warnings = Vec::new();
    let games = data::load_games(&dir, &mut warnings);
    let _ = std::fs::remove_dir_all(&dir);

    assert!(warnings.is_empty(), "读取临时目录出现告警：{warnings:?}");
    assert_eq!(games.len(), 1);
    let game = &games[0];
    assert_eq!(game.id, "sample-game");
    assert_eq!(game.name, "示例游戏");
    assert_eq!(game.name_en, "Sample Game");
    assert_eq!(game.platform, "PC");
    assert_eq!(game.year, Some(2016));
    assert_eq!(game.mechanism_tags, vec!["复杂系统耦合", "资源循环"]);
    assert_eq!(game.role_fit, vec![RoleFit::System]);
    assert_eq!(game.priority, Priority::Main);
    assert_eq!(game.play_status, Some(PlayStatus::Ongoing));
    assert_eq!(
        game.hours_band,
        Some(HoursBandValue {
            band: HoursBand::Over500,
            estimated: true
        })
    );
    assert_eq!(game.completion, "主线通关");
    assert_eq!(game.difficulty_mode, "普通");
    assert_eq!(game.score, Some(9.5));
    assert_eq!(game.one_line_observation, "观察");
    assert_eq!(game.limitation, "限制");
    assert_eq!(game.notes, "长文\n\n- 一\n- 二");
    assert_eq!(game.honesty_note, "仅玩 mod 未制作");
    assert_eq!(game.evidence_links, vec!["成就截图|img/a.png"]);
    assert!(game.has_breakdown);
    assert_eq!(game.interview_points, vec!["点1", "点2", "点3"]);
    assert!(!game.cover_only);
    assert_eq!(game.cover, "cover.jpg");
}

/// 目录里没有 `card.toml` 时要告警（多半是放错了位置），并跳过该目录。
#[test]
fn test_load_games_should_warn_when_card_missing() {
    let dir = temp_dir("games-missing");
    std::fs::create_dir_all(dir.join("empty-game")).unwrap();

    let mut warnings = Vec::new();
    let games = data::load_games(&dir, &mut warnings);
    let _ = std::fs::remove_dir_all(&dir);

    assert!(games.is_empty(), "缺 card.toml 的目录不该产出卡片");
    assert_eq!(warnings.len(), 1, "应有一条告警：{warnings:?}");
    assert!(warnings[0].contains("card.toml"), "告警要指明缺的文件");
}

/// 仓库里的 `games/` 必须能无告警地全部读出、id（目录名）唯一、每张卡片都有 name。
#[test]
fn test_games_should_load_without_warnings_and_unique_ids() {
    let mut warnings = Vec::new();
    let games = data::load_games(&repo_root().join("games"), &mut warnings);
    assert!(warnings.is_empty(), "读取 games/ 出现告警：{warnings:?}");
    assert!(!games.is_empty(), "games/ 下应至少有一张游戏卡片");

    let mut ids: Vec<&str> = games.iter().map(|game| game.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), games.len(), "游戏 id（目录名）不能重复");

    for game in &games {
        assert!(
            !game.name.trim().is_empty(),
            "游戏卡片缺少 name（id={}）",
            game.id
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
        let _ = (&project.purpose, &project.url);
    }
}

/// 枚举的 `ALL` 必须覆盖全部取值、且 `as_str` 两两不同（筛选栏与文档都依赖它）；
/// 优先级徽章文案与样式后缀也要与卡片上的 CSS 类对得上。
#[test]
fn test_enums_all_should_list_every_variant_and_unique_labels() {
    assert_eq!(RoleFit::ALL.len(), 4);
    assert_eq!(Priority::ALL.len(), 3);
    assert_eq!(PlayStatus::ALL.len(), 6);
    assert_eq!(HoursBand::ALL.len(), 4);

    let groups: [(&str, Vec<&str>); 4] = [
        ("RoleFit", RoleFit::ALL.iter().map(|v| v.as_str()).collect()),
        (
            "Priority",
            Priority::ALL.iter().map(|v| v.as_str()).collect(),
        ),
        (
            "PlayStatus",
            PlayStatus::ALL.iter().map(|v| v.as_str()).collect(),
        ),
        (
            "HoursBand",
            HoursBand::ALL.iter().map(|v| v.as_str()).collect(),
        ),
    ];
    for (name, labels) in groups {
        let mut unique = labels.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), labels.len(), "{name} 的 as_str 有重复");
    }

    // 覆盖列表在卡片上只写「覆盖」，样式后缀与 CSS 类名一致
    assert_eq!(Priority::Main.badge(), "主拆解");
    assert_eq!(Priority::Cover.badge(), "覆盖");
    assert_eq!(Priority::Main.class(), "main");
    assert_eq!(Priority::Extra.class(), "extra");
    assert_eq!(Priority::Cover.class(), "cover");
}
