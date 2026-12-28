# games —— 游戏卡片（策划向）

一个游戏一个目录，由 `webpage/build.rs` 在编译期汇总成游戏页（`/games/`）的卡片列表。
**怎么填才像一份策划向的作品集**见同目录的 [写作指南](写作指南.md)；AI 助手加载 `gamecard` skill 时有同一套规则。

## 目录结构

```text
games/
├── README.md          # 本文件：字段表与机制
├── 写作指南.md        # 怎么写得像策划视角
└── <id>/              # 一个游戏一个目录；<id> 是 ASCII 短名，同时用作锚点与图片 URL
    ├── card.toml      # 卡片数据（唯一必须有的文件）
    ├── cover.jpg      # 可选封面（编辑器上传时统一转成 800 px 宽的 JPEG）
    └── ...            # 其它证据图（成就截图等），在 evidence_links 里按相对路径引用
```

> `<id>` 只用小写字母、数字与 `-`。它出现在 `#game-<id>` 锚点和 `/games/<id>/cover.jpg` 里——
> 改目录名等于换掉卡片地址。

## 字段表

| TOML 键 | 类型 / 取值 | 折叠态 | 说明 |
|---|---|---|---|
| `name` | string | 标题 | 中文名，可附英文名（必填） |
| `name_en` | string | 跟在标题后 | 英文名 / 系列名 |
| `platform` | string | 展开态 | PC / Nintendo Switch / GBA / Android… |
| `year` | number | 展开态 | 发行年，仅作背景，不参与排序 |
| `mechanism_tags` | string[] | 最多 3 个徽章 | 机制标签（如 `复杂系统耦合`、`资源循环`），替代「好玩」这类感受标签 |
| `role_fit` | string[] | 一行 | 岗位方向：`系统/数值/技术策划`、`任务/叙事`、`关卡/战斗`、`用研/运营` |
| `priority` | string | 徽章 | `主拆解` / `补充案例` / `覆盖列表`；缺省 `覆盖列表` |
| `play_status` | string | 一行 | `已通关` / `全要素` / `全成就` / `最高难度` / `进行中` / `浅尝` |
| `hours_band` | string | 一行 | `<20h` / `20–100h` / `100–500h` / `500h+`，不确定就加 `（估）` |
| `completion` | string | 一行 | 完成度：主线通关、全图鉴、全成就、最高难度、全地图、多周目 |
| `difficulty_mode` | string | 展开态 | 普通 / 最高难度 / 攻略配置 / 自限 / 联机为主 |
| `score` | number | 展开态（弱化） | 10 分制；**只作参考，不参与排序** |
| `one_line_observation` | string（**Markdown**） | 2 行纯文本截断 | 一句话观察：必须是设计观察，不是「好玩」；展开态渲染 Markdown |
| `limitation` | string（**Markdown**） | 展开态 | 缺点 / 代价 / 痛点 |
| `honesty_note` | string（**Markdown**） | 小 `i` 图标（纯文本） | 诚实边界：仅玩 mod 未制作、攻略配置下通关、朋友开黑为主… |
| `evidence_links` | string[] | 展开态 | 每项 `标签\|地址`；`http` 开头是外链，否则按游戏目录内的相对文件 |
| `interview_points` | string[]（**每条 Markdown**） | 展开态 | 3 个可被追问的面试点 |
| `has_breakdown` | bool | 「拆解 →」按钮 | **是否生成拆解页**（`/games/<id>/`）；缺省 `false`。覆盖项会忽略它 |
| `notes` | string（**Markdown**） | 拆解页 | 拆解长文：**只在拆解页里显示**（卡片上不渲染；空 = 拆解页没有正文） |
| `cover_only` | bool | 弱化样式 | 覆盖项：不展开长评（`priority = 覆盖列表` 时自动视为覆盖项） |
| `cover` | string | 缩略图 | 封面文件名（相对游戏目录，如 `cover.jpg`） |

折叠态默认只显示：`name`、`priority` 徽章、`role_fit`、`mechanism_tags`、`play_status + hours_band + completion`、`one_line_observation` 截断，以及开了 `has_breakdown` 时的「拆解 →」按钮；
展开态再显示其余字段（`platform` / `year` / `score` / `difficulty_mode` / `limitation` / `honesty_note` / `evidence_links` / `interview_points`）。

枚举写错（比如把「已通关」写成「通关」）会让 `card.toml` 解析失败，`cargo test` 会直接红——这是有意的，别在构建脚本里加容错。

## 排序与筛选

+ 构建期排序（`webpage/build/data.rs::sort_games`）：`priority` → `role_fit`（取最靠前的岗位）→ `hours_band`（时长多的在前）→ `name`；**不按 `score`**
+ 运行期筛选（`ts/filter.ts`）：关键字（中英文名子串）+ facet 复选框，**组内 OR、组间 AND**，整组取消勾选 = 什么都不显示
+ facet 分组由 `webpage/build/util.rs::game_facets` 从卡片聚合：优先级（恒定）→ 游玩状态 → 岗位方向 → 机制标签（出现次数降序）→ 游玩时长；没有卡片用到的组不渲染
+ 卡片 `<li>` 上的 `data-*`：`data-name`、`data-mechanism`、`data-role`、`data-priority`、`data-status`、`data-hours`、`data-completion`、`data-honesty`

## 长文本（Markdown）与插图

这几处按 **Markdown** 写，展开态按 Markdown 渲染（折叠态只显示去标记的纯文本）：

+ `one_line_observation`、`limitation`、`honesty_note`
+ `interview_points` 的**每一条**
+ `notes`（拆解长文：只在**拆解页** `/games/<id>/` 里渲染，卡片上不显示）

支持：标题、段落、**粗体** / 斜体 / 删除线、行内代码与代码块、列表、引用、表格、链接、图片；
「回车就换行」（软换行渲染成 `<br>`，等价 GFM breaks）。

插图写 `![说明](文件名)`，文件名是 `games/<id>/` 下的**单层文件名**，渲染时改写成
`/games/<id>/<文件名>`。编辑器里点字段右侧的「＋ 插入图片」上传，会自动在光标处插入这行 Markdown。

安全与限制（实现见 `webpage/build/markdown.rs`）：

+ **不输出原始 HTML**：写 `<script>`、`<b>` 之类会被丢弃（正文只认 Markdown 渲染出的 HTML）
+ 链接 / 图片只放行 `http(s)://`、`mailto:` 与本地单层文件名；`javascript:`、`../`、带目录的路径一律降级——链接只留文字、图片整条丢弃
+ 折叠态不出现图片与 Markdown 标记（`game-observation` 与诚实边界的 `title` 都是纯文本）
+ 引用的本地图片不存在时：构建期发 `cargo:warning`，编辑器里是黄色提醒（都不拦保存）

## 拆解页（`/games/<id>/`）

`has_breakdown = true`（且不是覆盖项）的卡片会额外生成一页 `dist/games/<id>/index.html`，
折叠态右上角出现「**拆解 →**」按钮（同标签页跳转）；这一页就是那张卡的详细解释：

+ 标题（`name` + `name_en` + 优先级徽章 + 机制标签）
+ 事实行（平台 / 年份 / 岗位 / 状态 / 时长 / 完成度 / 难度 / 评分）
+ 一句话观察 → **拆解长文（`notes`，Markdown，可插图）** → 限制 / 代价 → 诚实边界 → 证据 → 面试可讲点 → 封面大图
+ 右下角浮动按钮组（与书本页同一套）：「← 返回游戏列表」（`/games/`）+「← 返回首页」（`/`）；整页零 JS

规则与提醒（`build.rs` 的 `cargo:warning` 与编辑器的黄色提醒同源，都只提醒、不拦构建）：

| 情况 | 提醒 |
|---|---|
| `priority = 主拆解` 但 `has_breakdown` 没开 | 主拆解卡片应该有拆解页 |
| 开了 `has_breakdown` 但 `notes` 为空 | 拆解页会没有正文 |
| 写了 `notes` 但没开 `has_breakdown` | 这段长文不会显示 |
| 覆盖项开了 `has_breakdown` | 会被忽略（覆盖项没有「拆解 →」按钮） |

## 图片

+ 图片与 `card.toml` 同目录；`cover`、`evidence_links` 与 Markdown 里的插图都写**相对游戏目录**的路径
+ 构建时 `games/<id>/` 下除 `card.toml` 以外的文件会被拷到 `dist/games/<id>/`，页面用 `/games/<id>/<文件名>` 引用
+ 封面用编辑器上传：自动缩到 800 px 宽、存成 `cover.jpg` 并写好 `cover` 字段
+ 正文插图用编辑器上传：PNG 保持 PNG、其它转 JPEG，限宽 1200 px，重名自动追加 `-2`、`-3`…

## 编辑与校验

> 完整的启动 / 本地预览步骤（编辑器 + 整站预览）见 [本地开发与预览](../本地开发与预览.md)。

+ **图形界面（推荐）**：在仓库根跑 `cargo run --manifest-path tools/gamecard-editor/Cargo.toml`，
  打开 <http://127.0.0.1:8787/>：左侧选卡片、中间改表单、右侧实时预览（与线上同一份模板与 CSS），
  点「保存」才写回 `card.toml`；表单会一次列出全部校验错误，缺字段另有黄色提醒；
  Markdown 字段带语法提示与「＋ 插入图片」按钮；长文本保存成 TOML 的多行字符串 `"""…"""`，方便手改
+ **手改**也可以：改完跑 `cargo test --manifest-path webpage/Cargo.toml`，
  目录结构、枚举取值、`hours_band` 写法写错都会直接失败
+ **本地看效果**：`cd webpage; npm run build; cargo build --release`，
  再 `uv run --no-project python -m http.server 8088 --directory webpage/dist`，
  打开 <http://localhost:8088/games/> 检查折叠态 / 展开态 / 筛选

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
honesty_note = ""
evidence_links = ["成就截图|img/achievements.png"]
interview_points = ["系统耦合", "数值膨胀", "事件节奏"]
has_breakdown = true
notes = """
## 系统耦合

- **经济**决定舰队上限 → 上限决定你能打多远
- **危机**把滚雪球掰成周期性备战

![危机时间线](crisis.png)
"""
cover_only = false
cover = "cover.jpg"
```

## 现状（2026-12 迁移说明）

早期的 65 个 `games/*.toml` 是**保守迁移**过来的：只保留了有依据的字段
（`name` / `platform` / `year` / `play_status`（旧 `status` 映射）/ `score` / 旧 `review` → `one_line_observation`），
`priority` 统一 `覆盖列表` 且 `cover_only = true`（`has_breakdown` 为假 → 没有拆解页），
机制标签 / 岗位 / 时长 / 完成度 / 限制 / 边界 / 面试点全部留空。
**这些空字段用编辑器逐条补**（补完把 `priority` 调成 `主拆解` 或 `补充案例`，卡片就会自动排到前面并展开）。
