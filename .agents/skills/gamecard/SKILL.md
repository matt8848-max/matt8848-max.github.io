---
name: gamecard
description: 新增或修改游戏策划卡片（games/<id>/card.toml 与同目录图片/封面）。当用户要求"添加/新增一个游戏卡片"、"改游戏评价/游戏列表"、或涉及 games/ 数据（字段、机制标签、优先级、岗位方向、封面图片）时触发。说明目录结构、字段与枚举取值、排序与筛选语义、本地编辑器（tools/gamecard-editor）与校验命令。
---

# gamecard —— 新增 / 修改游戏卡片

指导 AI 在本项目（个人静态主页：Rust `build.rs` 生成纯静态 HTML + TypeScript 交互）里新增或修改一张游戏卡片。
卡片是**策划向作品集**：折叠态负责筛选与吸引点击，展开态承担证明策划能力。

## 何时使用

- 用户要求「新增 / 添加一款游戏卡片」「把某款游戏加进游戏页」
- 用户要求修改某张卡片的字段（优先级、机制标签、时长、观察、诚实边界…）
- 需要给卡片加封面 / 证据图
- 需要批量补全（例如把保守迁移留下的空字段填起来）

## 目录与存储

- **一个游戏一个目录**：`games/<id>/`，`<id>` 是 ASCII 小写短名（只允许小写字母、数字与 `-`）
- `games/<id>/card.toml` 存数据；封面（`cover.jpg`）与证据图与它同级
- `<id>` 会出现在锚点 `#game-<id>` 与图片 URL `/games/<id>/cover.jpg` 里，改名等于换地址
- `games/README.md` 是面向人的字段表，`games/写作指南.md` 是写作指南（**写之前先读它**）

## 字段（TOML 键 → 含义）

| TOML 键 | 取值 / 类型 | 说明 |
|---|---|---|
| `name` | string | 中文名（必填） |
| `name_en` | string | 英文名 / 系列名 |
| `platform` | string | `PC`、`Nintendo Switch`、`Game Boy Advance`… |
| `year` | number | 发行年（不参与排序） |
| `mechanism_tags` | string[] | 机制标签：`复杂系统耦合`、`资源循环`、`长线养成`…（**不要写「好玩」这类感受**） |
| `role_fit` | string[] | 只能取：`系统/数值/技术策划`、`任务/叙事`、`关卡/战斗`、`用研/运营` |
| `priority` | string | 只能取：`主拆解`、`补充案例`、`覆盖列表`（缺省 `覆盖列表`） |
| `play_status` | string | 只能取：`已通关`、`全要素`、`全成就`、`最高难度`、`进行中`、`浅尝` |
| `hours_band` | string | `<20h`、`20–100h`、`100–500h`、`500h+`，不确定加 `（估）` |
| `completion` | string | 主线通关、全图鉴、全成就、最高难度、全地图、多周目 |
| `difficulty_mode` | string | 普通 / 最高难度 / 攻略配置 / 自限 / 联机为主 |
| `score` | number | 10 分制，**弱化展示、不参与排序** |
| `one_line_observation` | string（**Markdown**） | 一句话观察：必须是设计观察，不是「好玩」；折叠态只显示去标记的纯文本 2 行 |
| `limitation` | string（**Markdown**） | 缺点 / 代价 / 痛点（仅展开态） |
| `honesty_note` | string（**Markdown**） | 诚实边界（仅玩 mod、攻略配置下通关、朋友开黑为主…；空 = 无边界）；折叠态小 `i` 的 `title` 用纯文本 |
| `evidence_links` | string[] | 每项 `标签\|地址`；`http` 开头是外链，否则按游戏目录内的相对文件 |
| `interview_points` | string[]（**每条 Markdown**） | 3 个可被追问的面试点 |
| `has_breakdown` | bool | **是否有拆解页**（`/games/<id>/index.html`，缺省 `false`）；开了才会显示「拆解 →」按钮并生成页面，覆盖项会忽略它 |
| `notes` | string（**Markdown**） | 拆解长文：**只在拆解页里显示**（卡片上不渲染；空 = 拆解页没正文） |
| `cover_only` | bool | 覆盖项（弱化、不展开）；`priority = 覆盖列表` 时自动视为覆盖项 |
| `cover` | string | 封面文件名（相对游戏目录，如 `cover.jpg`） |

折叠态默认只显示：`name`、`priority` 徽章、`role_fit`、`mechanism_tags`（最多 3 个）、
`play_status + hours_band + completion`、`one_line_observation`（2 行截断），以及 `has_breakdown` 开启时的「拆解 →」按钮。

### 拆解页（`/games/<id>/`）

+ 生成条件：`has_breakdown = true` **且** 不是覆盖项（`cover_only` / `priority = 覆盖列表`）
+ 页面内容：标题（name / name_en / 优先级徽章 / 机制标签）+ 事实行 + 一句话观察 + **`notes` 长文（Markdown，可插图）**
  + 限制 / 代价 + 诚实边界 + 证据 + 面试可讲点 + 封面大图；右下角是「← 返回游戏列表」「← 返回首页」浮动按钮；整页零 JS
+ 提醒（`cargo:warning` 与编辑器黄色提醒同源，都不拦保存）：`主拆解` 却没开 `has_breakdown` /
  开了 `has_breakdown` 但 `notes` 为空 / 写了 `notes` 却没开开关 / 覆盖项开了开关

## Markdown 字段与插图

`one_line_observation` / `limitation` / `honesty_note` / `interview_points`（每条）/ `notes` 按 **Markdown** 写：

+ 写得长就用 `notes`（拆解页的正文）；卡片和折叠态都看不到它，别把关键信息只写在 `notes` 里，且要记得开 `has_breakdown`
+ 插图：`![说明](文件名)`，文件名必须是 `games/<id>/` 下的**单层文件名**（渲染时改写成 `/games/<id>/<文件名>`）；
  编辑器里点字段右侧「＋ 插入图片」上传并自动插入（PNG 保持 PNG、其它转 JPEG，限宽 1200 px）
+ 不输出原始 HTML（`<script>`、`<b>` 会被丢弃）；链接只放行 `http(s)://`、`mailto:` 与本地单层文件名
+ 软换行渲染成 `<br>`（回车即换行）；支持标题 / 列表 / 引用 / 表格 / 代码块
+ 引用的本地图片不存在时：构建期 `cargo:warning` + 编辑器黄色提醒（都不拦保存）
+ 长文本在 TOML 里写成多行字符串 `"""…"""`（编辑器保存时自动这样写）

## 关键约束

1. **枚举写错会让 `card.toml` 解析失败**：`tests/build_data.rs` 里 `test_games_should_load_without_warnings_and_unique_ids`
   会因解析告警直接失败（有意的，别在构建脚本里加容错）。
2. **排序不按 `score`**：`webpage/build/data.rs::sort_games` 按 `priority` → `role_fit` → `hours_band` → `name`。
3. **机制标签是自由词表**，筛选栏由全部卡片聚合生成（按出现次数降序）。同义要合并，别造近义词。
4. **图片相对游戏目录**：构建时 `games/<id>/` 下除 `card.toml` 外的文件会被拷到 `dist/games/<id>/`。
5. `id` 不写进 `card.toml`（由目录名注入）；没有 `tags` / `release_date` / `rating` / `review` 这些旧字段。
6. 写作口径（机制标签怎么选、观察怎么写、诚实边界模板句、面试点怎么写）**照 `games/写作指南.md`**，不要自己发挥。
7. 长文本按 **Markdown** 写（见上节），图片一律放 `games/<id>/` 下、Markdown 里只写文件名。

## 步骤

1. 先读 `games/写作指南.md`；要看现有例子就读 `games/<id>/card.toml`。
2. 新建目录 `games/<id>/`，写 `card.toml`（字段格式见上表；空字段可以不写）。
3. **优先用编辑器**（能实时预览、一次列出全部校验错误）：
   `cargo run --manifest-path tools/gamecard-editor/Cargo.toml`，打开 <http://127.0.0.1:8787/>；
   封面用「上传封面」按钮（自动缩到 800 px 宽并存 `cover.jpg`）。
4. 校验：
   - `cargo test --manifest-path webpage/Cargo.toml`（目录结构 / 枚举 / `hours_band` 写错会红）
   - `cargo test --manifest-path tools/gamecard-editor/Cargo.toml`（改了编辑器代码时）
5. 本地看效果：`cd webpage; npm run build; cargo build --release`，
   再 `uv run --no-project python -m http.server 8088 --directory webpage/dist`，打开 <http://localhost:8088/games/>。

## 示例

`games/stellaris/card.toml`：

```toml
name = "群星"
name_en = "Stellaris"
platform = "PC"
year = 2016
mechanism_tags = ["复杂系统耦合", "资源循环", "长线养成"]
role_fit = ["系统/数值/技术策划"]
priority = "主拆解"
play_status = "进行中"
hours_band = "500h+"
completion = "主线通关、全要素"
difficulty_mode = "普通"
score = 10
one_line_observation = "经济—科技—外交—危机互相牵制，适合拆数值膨胀与事件节奏。"
limitation = "后期操作密度高，事件节奏与数值膨胀需要分开看。"
evidence_links = ["成就截图|img/achievements.png"]
interview_points = ["系统耦合", "数值膨胀", "事件节奏"]
has_breakdown = true
cover = "cover.jpg"
```

## 参考

- 字段表与排序 / 筛选机制：`games/README.md`
- 写作指南：`games/写作指南.md`
- 数据模型与排序：`webpage/build/data.rs`
- 卡片模板（折叠 / 展开 / 覆盖项）：`webpage/build/util.rs` 的 `game_card`
- 编辑器：`tools/gamecard-editor/`（读写的校验逻辑在 `src/form.rs`）
