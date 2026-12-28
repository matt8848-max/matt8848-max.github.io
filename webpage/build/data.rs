//! 构建期数据模型：解析内容源（`books/`、`mdbooks/`、`games/`、`projects/`）的 TOML，
//! 并在构建期完成排序（原先前端运行期的 `src/data.rs` 检索逻辑已拆掉：
//! 「是否显示」由 `ts/filter.ts` 负责，排序则在这里一次完成，页面直接按序输出）。
//!
//! 供 `build.rs` 与集成测试（`tests/build_data.rs`）通过 `#[path]` 共用。

use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};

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

/// 策划岗位方向（`role_fit` 的取值）。
///
/// 变体声明顺序即页面筛选栏与构建期排序（[`sort_games`]）使用的权重顺序。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
pub enum RoleFit {
    /// 系统 / 数值 / 技术策划
    #[serde(rename = "系统/数值/技术策划")]
    System,
    /// 任务 / 叙事
    #[serde(rename = "任务/叙事")]
    Quest,
    /// 关卡 / 战斗
    #[serde(rename = "关卡/战斗")]
    Level,
    /// 用研 / 运营
    #[serde(rename = "用研/运营")]
    Research,
}

impl RoleFit {
    /// 全部岗位方向（筛选栏与文档用的固定顺序）。
    pub const ALL: &'static [RoleFit] = &[
        RoleFit::System,
        RoleFit::Quest,
        RoleFit::Level,
        RoleFit::Research,
    ];

    /// TOML 里的写法；同时用作 `data-role` 与筛选框的取值。
    pub fn as_str(self) -> &'static str {
        match self {
            RoleFit::System => "系统/数值/技术策划",
            RoleFit::Quest => "任务/叙事",
            RoleFit::Level => "关卡/战斗",
            RoleFit::Research => "用研/运营",
        }
    }

    /// 在 [`RoleFit::ALL`] 中的序号（越小越靠前），也是排序权重。
    pub fn rank(self) -> usize {
        RoleFit::ALL
            .iter()
            .position(|role| *role == self)
            .unwrap_or(usize::MAX)
    }
}

/// 卡片优先级（`priority`）：决定卡片视觉权重与排序。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
pub enum Priority {
    /// 主拆解：有拆解页（`has_breakdown`）且在 `notes` 里写了完整拆解，卡片排在最前、允许展开
    #[serde(rename = "主拆解")]
    Main,
    /// 补充案例：可展开但不占主位
    #[serde(rename = "补充案例")]
    Extra,
    /// 覆盖列表：只出现在列表里，弱化样式、不展开
    #[serde(rename = "覆盖列表")]
    Cover,
}

impl Default for Priority {
    /// 没写 `priority` 时按「覆盖列表」处理：未声明优先级就不该抢视觉权重。
    fn default() -> Self {
        Priority::Cover
    }
}

impl Priority {
    /// 全部优先级（从高到低）。
    pub const ALL: &'static [Priority] = &[Priority::Main, Priority::Extra, Priority::Cover];

    /// TOML 里的写法；同时用作 `data-priority` 与筛选框的取值。
    pub fn as_str(self) -> &'static str {
        match self {
            Priority::Main => "主拆解",
            Priority::Extra => "补充案例",
            Priority::Cover => "覆盖列表",
        }
    }

    /// 徽章文字：覆盖列表在卡片上只写「覆盖」，避免徽章过长挤压标题。
    pub fn badge(self) -> &'static str {
        match self {
            Priority::Cover => "覆盖",
            other => other.as_str(),
        }
    }

    /// 徽章样式类后缀（`games-priority-<class>`）。
    pub fn class(self) -> &'static str {
        match self {
            Priority::Main => "main",
            Priority::Extra => "extra",
            Priority::Cover => "cover",
        }
    }

    /// 排序权重：主拆解 → 补充案例 → 覆盖列表。
    pub fn rank(self) -> usize {
        match self {
            Priority::Main => 0,
            Priority::Extra => 1,
            Priority::Cover => 2,
        }
    }
}

/// 游玩状态（`play_status`）：不要只写「玩过」，要写到程度。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
pub enum PlayStatus {
    /// 主线已通关
    #[serde(rename = "已通关")]
    Completed,
    /// 全要素收集完成
    #[serde(rename = "全要素")]
    AllContent,
    /// 全成就
    #[serde(rename = "全成就")]
    AllAchievements,
    /// 最高难度通关
    #[serde(rename = "最高难度")]
    HighestDifficulty,
    /// 还在推进中
    #[serde(rename = "进行中")]
    Ongoing,
    /// 浅尝辄止
    #[serde(rename = "浅尝")]
    Tasted,
}

impl PlayStatus {
    /// 全部游玩状态（固定顺序）。
    pub const ALL: &'static [PlayStatus] = &[
        PlayStatus::Completed,
        PlayStatus::AllContent,
        PlayStatus::AllAchievements,
        PlayStatus::HighestDifficulty,
        PlayStatus::Ongoing,
        PlayStatus::Tasted,
    ];

    /// TOML 里的写法；同时用作 `data-status` 与展示文案。
    pub fn as_str(self) -> &'static str {
        match self {
            PlayStatus::Completed => "已通关",
            PlayStatus::AllContent => "全要素",
            PlayStatus::AllAchievements => "全成就",
            PlayStatus::HighestDifficulty => "最高难度",
            PlayStatus::Ongoing => "进行中",
            PlayStatus::Tasted => "浅尝",
        }
    }
}

/// 游玩时长档（`hours_band`）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HoursBand {
    /// 20 小时以内
    Under20,
    /// 20–100 小时
    From20To100,
    /// 100–500 小时
    From100To500,
    /// 500 小时以上
    Over500,
}

impl HoursBand {
    /// 全部时长档（从短到长）。
    pub const ALL: &'static [HoursBand] = &[
        HoursBand::Under20,
        HoursBand::From20To100,
        HoursBand::From100To500,
        HoursBand::Over500,
    ];

    /// 展示文案（`20–100h` 用的是 en dash `–`，与文档一致）。
    pub fn as_str(self) -> &'static str {
        match self {
            HoursBand::Under20 => "<20h",
            HoursBand::From20To100 => "20–100h",
            HoursBand::From100To500 => "100–500h",
            HoursBand::Over500 => "500h+",
        }
    }

    /// 排序权重：玩得越久越靠前（`500h+` 为 0）。
    pub fn rank(self) -> usize {
        match self {
            HoursBand::Over500 => 0,
            HoursBand::From100To500 => 1,
            HoursBand::From20To100 => 2,
            HoursBand::Under20 => 3,
        }
    }
}

/// `hours_band` 的解析结果：时长档 + 是否估算（原文带 `（估）` 后缀）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HoursBandValue {
    /// 时长档
    pub band: HoursBand,
    /// 是否估算（页面会显示成「500h+（估）」）
    pub estimated: bool,
}

/// 解析 `hours_band` 文本：四档之一，可带 `（估）` 后缀表示「不确定，是估的」。
///
/// 兼容各种连字符写法（`–` U+2013、`—` U+2014、`−` U+2212 都按 `-` 处理），
/// 否则手写 TOML 时换个破折号就会被判非法。
pub fn parse_hours_band(raw: &str) -> Result<HoursBandValue, String> {
    let trimmed = raw.trim();
    let (text, estimated) = match trimmed
        .strip_suffix("（估）")
        .or_else(|| trimmed.strip_suffix("(估)"))
    {
        Some(rest) => (rest.trim(), true),
        None => (trimmed, false),
    };
    let normalized: String = text
        .chars()
        .map(|ch| match ch {
            '–' | '—' | '−' => '-',
            other => other,
        })
        .collect();
    let band = match normalized.as_str() {
        "<20h" => HoursBand::Under20,
        "20-100h" => HoursBand::From20To100,
        "100-500h" => HoursBand::From100To500,
        "500h+" => HoursBand::Over500,
        _ => {
            return Err(format!(
                "非法的 hours_band：{raw:?}（应为 <20h / 20–100h / 100–500h / 500h+，可加「（估）」后缀）"
            ))
        }
    };
    Ok(HoursBandValue { band, estimated })
}

impl<'de> Deserialize<'de> for HoursBandValue {
    /// 自定义反序列化：让 `hours_band` 在 TOML 里直接写 `"20–100h（估）"` 这种可读文本，
    /// 解析失败按普通字段错误上报（`cargo test` 会因解析告警直接失败）。
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        parse_hours_band(&raw).map_err(serde::de::Error::custom)
    }
}

/// `games/<id>/card.toml` 解析出的一张游戏卡片。
///
/// 字段与「折叠态 / 展开态」的对应关系见 `games/README.md` 与 `games/写作指南.md`。
/// 除 `name` 外全部可省略：保守迁移过来的老卡片只填有依据的字段，其余留空。
#[derive(Debug, Default, Deserialize)]
pub struct GameEntry {
    /// 稳定标识，用于锚点与封面 URL：取 `games/<id>/` 的**目录名**，
    /// 不写进 `card.toml`（由 [`load_games`] 注入），避免文件名与内容不一致。
    #[serde(skip)]
    pub id: String,
    /// 中文名（必填）
    pub name: String,
    /// 英文名 / 系列名
    #[serde(default)]
    pub name_en: String,
    /// 平台（PC / Nintendo Switch / …）
    #[serde(default)]
    pub platform: String,
    /// 发行年（仅作背景，不参与排序）
    #[serde(default)]
    pub year: Option<u32>,
    /// 机制标签（自由词表，筛选栏由全部卡片聚合生成）
    #[serde(default)]
    pub mechanism_tags: Vec<String>,
    /// 适配的策划岗位方向
    #[serde(default)]
    pub role_fit: Vec<RoleFit>,
    /// 卡片优先级（缺省「覆盖列表」）
    #[serde(default)]
    pub priority: Priority,
    /// 游玩状态
    #[serde(default)]
    pub play_status: Option<PlayStatus>,
    /// 游玩时长档（可带 `（估）`）
    #[serde(default)]
    pub hours_band: Option<HoursBandValue>,
    /// 完成度（主线通关 / 全图鉴 / 全成就 / 最高难度 / 全地图 / 多周目…）
    #[serde(default)]
    pub completion: String,
    /// 难度模式（普通 / 最高难度 / 攻略配置 / 自限 / 联机为主）
    #[serde(default)]
    pub difficulty_mode: String,
    /// 评分（10 分制，可选；只作弱化参考，**不参与排序**）
    #[serde(default)]
    pub score: Option<f64>,
    /// 一句话观察：必须是设计观察，不是「好玩」
    #[serde(default)]
    pub one_line_observation: String,
    /// 缺点 / 代价 / 痛点
    #[serde(default)]
    pub limitation: String,
    /// 诚实边界（仅玩 mod、攻略配置下通关、朋友开黑为主…；空 = 无边界）
    #[serde(default)]
    pub honesty_note: String,
    /// 证据链接：`标签|地址` 或纯地址；`http` 开头按外链，否则按本地文件（相对游戏目录）
    #[serde(default)]
    pub evidence_links: Vec<String>,
    /// 3 个可被追问的面试点（每条都是 Markdown）
    #[serde(default)]
    pub interview_points: Vec<String>,
    /// 是否有拆解页（`/games/<id>/index.html`）：开 = 生成独立页面，并在卡片上显示「拆解 →」按钮。
    /// 拆解正文写在同一张卡片的 [`notes`](Self::notes) 里；覆盖项（`cover_only` / 覆盖列表）会忽略它。
    #[serde(default)]
    pub has_breakdown: bool,
    /// 拆解长文（Markdown，可插图）：只在拆解页（`has_breakdown = true`）里显示；空 = 没有正文
    #[serde(default)]
    pub notes: String,
    /// 覆盖项：弱化样式、不展开长评（优先级为「覆盖列表」时自动视为覆盖项）
    #[serde(default)]
    pub cover_only: bool,
    /// 封面文件名（相对游戏目录，如 `cover.jpg`）；空表示无图
    #[serde(default)]
    pub cover: String,
}

impl GameEntry {
    /// 是否为覆盖项（不展开、用弱化样式）：显式 `cover_only` 或优先级为「覆盖列表」。
    pub fn is_cover_only(&self) -> bool {
        self.cover_only || self.priority == Priority::Cover
    }

    /// 岗位方向拼成一行（`、` 连接）；未填返回 `None`。
    pub fn role_line(&self) -> Option<String> {
        if self.role_fit.is_empty() {
            return None;
        }
        Some(
            self.role_fit
                .iter()
                .map(|role| role.as_str())
                .collect::<Vec<_>>()
                .join("、"),
        )
    }

    /// 时长文案（估算时带「（估）」）；未填返回 `None`。
    pub fn hours_text(&self) -> Option<String> {
        self.hours_band.map(|value| {
            if value.estimated {
                format!("{}（估）", value.band.as_str())
            } else {
                value.band.as_str().to_string()
            }
        })
    }

    /// 折叠态一行文案：`岗位 · 状态 · 时长 · 完成度`（空项跳过；全空返回 `None`）。
    pub fn folded_meta(&self) -> Option<String> {
        let completion = if self.completion.is_empty() {
            None
        } else {
            Some(self.completion.clone())
        };
        let parts: Vec<String> = [
            self.role_line(),
            self.play_status.map(|status| status.as_str().to_string()),
            self.hours_text(),
            completion,
        ]
        .into_iter()
        .flatten()
        .collect();
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" · "))
        }
    }

    /// 岗位排序权重：取所有岗位中最靠前的序号；未填岗位排最后。
    pub fn role_rank(&self) -> usize {
        self.role_fit
            .iter()
            .map(|role| role.rank())
            .min()
            .unwrap_or(usize::MAX)
    }

    /// 时长排序权重；未填时长排最后。
    pub fn hours_rank(&self) -> usize {
        self.hours_band
            .map(|value| value.band.rank())
            .unwrap_or(usize::MAX)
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

/// 读取 `games/` 下的全部游戏卡片（`games/<id>/card.toml`，`<id>` 为目录名）。
///
/// 目录布局：每个游戏一个目录，`card.toml` 存卡片数据，封面 / 证据图与它同级
/// （如 `games/<id>/cover.jpg`，页面用 `/games/<id>/cover.jpg` 引用）。
/// `games/` 根下的文档（`README.md`、`写作指南.md`）不参与读取。
pub fn load_games(games_dir: &Path, warnings: &mut Vec<String>) -> Vec<GameEntry> {
    let mut items = Vec::new();
    let Ok(entries) = std::fs::read_dir(games_dir) else {
        return items;
    };

    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();

    for dir in dirs {
        let Some(id) = dir.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let card = dir.join("card.toml");
        let text = match std::fs::read_to_string(&card) {
            Ok(text) => text,
            Err(err) => {
                // 目录里没有 card.toml 多半是放错了位置，直接告警而不是静默跳过
                warnings.push(format!("读取 {} 失败：{err}", card.display()));
                continue;
            }
        };
        match toml::from_str::<GameEntry>(&text) {
            Ok(mut game) => {
                game.id = id.to_string();
                items.push(game);
            }
            Err(err) => warnings.push(format!("解析 {} 失败：{err}", card.display())),
        }
    }

    items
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

/// 游戏卡片排序：`priority` → `role_fit`（取最靠前的岗位）→ `hours_band`（时长多的在前）
/// → `name` → `id`（均为升序）。
///
/// **`score` 不参与排序**：评分只作展开态里的弱化参考，排序体现的是「拆解价值」。
pub fn sort_games(games: &mut [GameEntry]) {
    games.sort_by(|a, b| {
        (
            a.priority.rank(),
            a.role_rank(),
            a.hours_rank(),
            a.name.as_str(),
            a.id.as_str(),
        )
            .cmp(&(
                b.priority.rank(),
                b.role_rank(),
                b.hours_rank(),
                b.name.as_str(),
                b.id.as_str(),
            ))
    });
}

/// 项目按名称升序（Rust 字符串序）——与旧 `search_projects` 的排序一致。
pub fn sort_projects(projects: &mut [ProjectEntry]) {
    projects.sort_by(|a, b| a.name.cmp(&b.name));
}
