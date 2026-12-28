# CLAUDE.md

本文件为 AI 编码助手提供本仓库的上下文与约束。

## 项目概览

- **目标**：个人静态主页，托管于 GitHub Pages
- **线上地址**：https://matt8848-max.github.io/
- **技术栈**：Rust 构建脚本（`build.rs` 生成**纯静态 HTML**，无 wasm）+ TypeScript（`ts/`，esbuild 打包成 `assets/site.js`）+ 手写 CSS（每页一个 CSS 文件）
- **页面**：主页（按钮入口）→「知识库」「游戏评价」「项目」；未知路径由站点根 `404.html` 兜底（GitHub Pages 行为）
- **路由**：真实路径多页：`/`、`/knowledge/`、`/games/`、`/projects/`（不使用哈希路由 / SPA）
- **代码位置**：站点工程在 `webpage/`（crate 根，产物 `webpage/dist/`）；仓库根目录放内容源（`books/` `mdbooks/` `games/` `projects/`）与 CI 文档

## 仓库结构

```
persona/
├── .agents/skills/rustweb/       # Rust/Web 开发规范知识库（编码 / 测试 / 工具链 / 部署）
├── .agents/skills/gamecard/      # 新增/修改游戏卡片的操作规范（可用 `gamecard` skill 加载）
├── .github/workflows/deploy.yml  # 构建并部署到 GitHub Pages
├── books/                        # 短文集：*.md + manifest.toml（名称/路径/简介）+ images/（配图，构建时拷进 dist/books/）
├── mdbooks/                      # mdbook 工程：<书名>/book.toml + manifest.toml（用图的书有 mermaid 资源）
├── games/                        # 游戏卡片：一个游戏一个目录（README.md / 写作指南.md + <id>/card.toml + 封面等图片）
├── projects/                     # 自用项目词条（一个项目一个 *.toml）
├── tools/gamecard-editor/        # 本地游戏卡片编辑器（独立 crate：表单 + 实时预览，读写 games/<id>/card.toml）
├── webpage/                      # 站点工程（crate 根，勿改名）
│   ├── Cargo.toml                # package.name = "webpage"；只有 build-dependencies + dev-dependencies
│   ├── build.rs                  # 站点生成器：汇总内容源，渲染 dist/ 整站（页面 HTML + books/ + assets/ + games/ 图片）
│   ├── build/util.rs             # 纯函数：转义 / 标识 / 页面模板 / 卡片模板 / 按钮注入 / defer_scripts
│   ├── build/markdown.rs         # 卡片长文本的 Markdown 渲染（不输出原始 HTML、链接/图片白名单）
│   ├── build/data.rs             # TOML 数据模型与读取、构建期排序（游戏卡片 = 枚举 + 排序键）
│   ├── ts/                       # TypeScript：filter.ts（纯函数）+ filter.test.ts + site.ts（DOM 入口）
│   ├── tsconfig.json / package.json / package-lock.json
│   ├── src/lib.rs                # 仅用于满足 Cargo「至少需要一个 target」
│   ├── tests/build_util.rs       # 构建脚本纯逻辑（HTML 注入 / 页面模板）的集成测试
│   ├── tests/build_data.rs       # 数据读取 / 排序 / 标签不变量的集成测试
│   ├── assets/                   # base.css + 每页一个 CSS + site.js（npm run build 产物，gitignore）+ 站点图标
│   └── dist/                     # build.rs 生成的整站产物（gitignore，CI 上传此目录）
└── 任务清单.md
```


## 常用命令

更细的本地启动 / 预览步骤（编辑器怎么起、整站怎么预览）见 [本地开发与预览](本地开发与预览.md)。

| 目的 | 命令 |
|---|---|
| 前端依赖安装 | `cd webpage; npm ci` |
| TS 类型检查 | `cd webpage; npm run typecheck`（`tsc --noEmit`） |
| TS 打包（生成 assets/site.js） | `cd webpage; npm run build` |
| TS 单测 | `cd webpage; npm test`（`node --test ts/*.test.ts`） |
| Rust 类型检查（最快） | `cargo check --manifest-path webpage/Cargo.toml` |
| Rust 测试 | `cargo test --manifest-path webpage/Cargo.toml` |
| 代码质量 | `cargo clippy --manifest-path webpage/Cargo.toml --all-targets -- -D warnings` |
| 格式化 | `cargo fmt --manifest-path webpage/Cargo.toml` |
| 生产构建（生成 dist/） | `cd webpage; npm run build; cargo build --release` |
| 本地预览 | `uv run --no-project python -m http.server 8088 --directory webpage/dist` |
| 游戏卡片编辑器（本地） | `cargo run --manifest-path tools/gamecard-editor/Cargo.toml`（默认 `--games-dir games --port 8787`） |
| 编辑器测试 | `cargo test --manifest-path tools/gamecard-editor/Cargo.toml` |

本机没有 `python` / `py`，起静态服务必须用 `uv run --no-project python`；本机有 `node`（v26）/ `npm`（v11）。
**顺序要求**：`npm run build` 必须在 `cargo build` 之前（`build.rs` 会把 `assets/site.js` 拷进 `dist/assets/`）。
`cargo build` / `cargo test` 会触发 `build.rs`，它需要 PATH 中有 `mdbook`（本地 MDbook v0.5.4，CI 由 `taiki-e/install-action` 安装 `mdbook@0.5.4`）。缺 `mdbook` 时仅告警、跳过 mdbook 书籍。
若书籍用了 ` ```mermaid ` 图表，`build.rs` 调 `mdbook build` 时还会拉起 `mdbook-mermaid` 预处理器，故本地也需 `mdbook-mermaid`（本地 v0.17.1，用 `mdbook-mermaid --version` 核对；CI 由 `taiki-e/install-action` 安装 `mdbook-mermaid@0.17.1`）。缺它时会让声明了 `[preprocessor.mermaid]` 的那本书构建失败（详见「关键约束」）。

## 内容管线（书籍 / 游戏）

- 内容源在仓库根：`books/`（单篇 `.md` + `images/` 配图）、`mdbooks/`（mdbook 工程）、`games/`（一个游戏一个目录 `games/<id>/card.toml` + 封面等图片）、`projects/`（一个项目一个 `.toml`）
- 两个书籍文件夹各有一个 `manifest.toml`，用 `[[book]]` 记录 `name` / `path` / `intro` /（可选）`id`
- 游戏卡片的字段、枚举与排序键定义在 `webpage/build/data.rs`（`GameEntry` / `RoleFit` / `Priority` / `PlayStatus` / `HoursBand`）；**不再有硬编码的 8 个樱井标签**（`build/tags.rs` 已删除），机制标签由卡片数据聚合
- `webpage/build.rs` 在编译期（生成 `webpage/dist/` 整站）：
  - 用 `pulldown-cmark` 把 `books/*.md` 转成静态 HTML → `dist/books/<id>.html`，并把 `books/` 下除 `.md` / `.toml` 以外的文件（配图）拷进 `dist/books/`（文章里用 `/books/images/xxx.png` 引用）
  - 调 `mdbook build --dest-dir` 把 mdbook 输出到 `dist/books/<id>/`
  - 书名用图（` ```mermaid ` 代码块）时：构建期由 `mdbook-mermaid` 预处理器把 mermaid 代码块转成 `<pre class="mermaid">`，再由浏览器端 `mermaid.min.js` 渲染成图
  - 给上述所有 HTML 在 **`<body>` 开标签之后**注入右下角浮动导航按钮组「返回主页」「返回知识库」（`build/util.rs` 的 `inject_nav_buttons`；知识库入口 `/knowledge/`，主页 `/`）。按钮必须紧跟 `<body>`，否则会被 mdbook 放在 body 末尾的同步脚本拖到最后才出现
  - mdbook 产物还做两步后处理：给同步 `<script src>` 加 `defer`（`defer_scripts`）；对源码里**没有** ```` ```mermaid ```` 的书剥离 mermaid 脚本（`strip_script_tags_containing`，每页省约 775 KB gzip）
  - 渲染 5 个页面：`dist/index.html`、`dist/knowledge/index.html`、`dist/games/index.html`、`dist/projects/index.html`、`dist/404.html`；条目**排序在构建期**完成（书名升序 / 游戏按 `priority → role_fit → hours_band → name`（**不按 `score`**）/ 项目名升序），并把搜索用的 `data-name`（小写）与 `data-*`（`data-mechanism` / `data-role` / `data-priority` / `data-status` / `data-hours` / `data-completion` / `data-honesty`）写进 HTML
  - 游戏卡片 HTML 由 `build/util.rs::game_card` 渲染（原生 `<details>/<summary>` 折叠；覆盖项不折叠；「拆解 →」按钮跳拆解页、诚实边界小 `i` 图标）；`GameCard::from_entry` 负责把 `GameEntry` 组装成视图
  - **拆解页**：`has_breakdown = true` 且非覆盖项的卡片，各生成一页 `dist/games/<id>/index.html`（`util::breakdown_page`：标题 + 事实行 + 观察 + `notes` 长文 + 限制/边界/证据/面试点 + 封面，右下角浮动按钮「← 返回游戏列表 / ← 返回首页」，整页零 JS）；浮动按钮组由 `util::floating_nav_snippet` 统一生成（`nav_buttons_snippet` 只是它的书本页包装）
  - 长文本字段（`one_line_observation` / `limitation` / `honesty_note` / `interview_points` 每条 / `notes`）走 `build/markdown.rs`（`pulldown-cmark`）：渲染 Markdown + 本地插图，折叠态只留去标记的纯文本（`to_plain`）；**不输出原始 HTML**，链接/图片只放行 `http(s)://`、`mailto:` 与本地单层文件名（改写成 `/games/<id>/<文件名>`）；构建期对「引用了不存在的本地图片」发 `cargo:warning`
  - 游戏目录里的图片（`games/<id>/` 下除 `card.toml` 外）拷到 `dist/games/<id>/`，页面用 `/games/<id>/cover.jpg` 引用
  - 把 `webpage/assets/` 整棵拷贝到 `dist/assets/`（含 `npm run build` 产出的 `site.js`）
- **运行期只做显示/隐藏**：`ts/filter.ts` 实现关键字（trim + 小写 + 子串）与 facet 筛选（**组内 OR、组间 AND**，整组未勾选 → 什么都不显示）；`ts/site.ts` 切换条目/空态的 `hidden` 与计数。折叠由 `<details>` 完成，不需要脚本；排序与全量数据都在 HTML 里，无 wasm、无 JSON 请求
- **静态资源引用**：页面里的 CSS/JS/图标一律用站点根绝对路径 `/assets/...`（`build.rs` 原样拷贝 `assets/`，不做文件名 hash）；`dist/404.html` 由 GitHub Pages 对未知路径返回
- 页面对书籍的链接使用站点根绝对路径（`/books/<id>.html`、`/books/<id>/index.html`），点击即整页跳转到静态页


## 新增 / 修改游戏卡片

游戏卡片的增改规则见 `.agents/skills/gamecard/`（可用 `gamecard` skill 加载）与 `games/写作指南.md`（怎么写才像策划向作品集），要点：

- 一个游戏一个目录：`games/<id>/card.toml`（`<id>` 为 ASCII 小写短名，同时用作锚点 `#game-<id>` 与图片 URL）；封面 / 证据图与它同级
- 字段（除 `name` 外均可省略）：`name` / `name_en` / `platform` / `year` / `mechanism_tags` / `role_fit` / `priority` / `play_status` / `hours_band` / `completion` / `difficulty_mode` / `score` / `one_line_observation` / `limitation` / `honesty_note` / `evidence_links` / `interview_points` / `has_breakdown` / `notes` / `cover_only` / `cover`（字段表见 `games/README.md`）
- **Markdown 字段**（`one_line_observation` / `limitation` / `honesty_note` / `interview_points` 每条 / `notes`）：可写长、可插图 `![说明](文件名)`（文件名是 `games/<id>/` 下的单层文件名）；折叠态只显示去标记的纯文本
- **拆解页开关**：`has_breakdown = true`（编辑器里的「有拆解页」复选框）→ 生成 `/games/<id>/index.html` 并在卡片上显示「拆解 →」；`notes` 是拆解页正文（卡片上不渲染）。提醒口径：`主拆解` 却没开开关 / 开了开关但 `notes` 为空 / 写了 `notes` 没开开关 / 覆盖项开了开关（构建 `cargo:warning` + 编辑器黄色提醒）
- 枚举：`priority`（主拆解 / 补充案例 / 覆盖列表）、`play_status`（已通关 / 全要素 / 全成就 / 最高难度 / 进行中 / 浅尝）、`role_fit`（系统/数值/技术策划、任务/叙事、关卡/战斗、用研/运营）、`hours_band`（`<20h` / `20–100h` / `100–500h` / `500h+`，可带 `（估）` 后缀）——写错会让卡片解析失败，`cargo test` 直接红
- 排序（`build/data.rs::sort_games`）：`priority` → `role_fit`（取最靠前的岗位）→ `hours_band`（时长多的在前）→ `name`；**不按 `score`**。知识库按 `name` 升序、项目按 `name` 升序
- 筛选（`ts/filter.ts`）：关键字 + facet 复选框（组内 OR、组间 AND，整组未勾选 → 什么都不显示）；facet 分组由 `build/util.rs::game_facets` 从卡片聚合（优先级 / 游玩状态 / 岗位方向 / 机制标签 / 时长），没有卡片用到的组不渲染
- 折叠用原生 `<details>/<summary>`：折叠态只显示 name / 优先级徽章 / 岗位 / 机制标签（最多 3 个）/ 状态 + 时长 + 完成度 / 观察（2 行截断）/ 有拆解页时显示「拆解 →」；展开态显示其余字段（不含 `notes`）；`cover_only` 或 `priority = 覆盖列表` 的卡片走弱化样式、不折叠
- 图形化编辑：`cargo run --manifest-path tools/gamecard-editor/Cargo.toml`（默认 `--games-dir games --port 8787`）；预览与线上共用 `build/util.rs::game_card` 与 `assets/games.css`，封面由它转成 800 px 宽的 JPEG；Markdown 字段带「＋ 插入图片」（正文插图限宽 1200 px、存 `games/<id>/`，PNG 保持 PNG）；含换行的长文本写成 TOML 多行字符串 `"""…"""`
- 校验流程：`cargo test --manifest-path webpage/Cargo.toml` → `clippy` / `fmt` → `cd webpage; npm run build; cargo build --release` → 本地预览 `http://localhost:8088/games/`（服务目录 `webpage/dist`）


## 新增项目词条

项目页（`/projects/`）列出一些自用的小项目，规则要点：

- 一个项目一个文件：`projects/<id>.toml`（`<id>` 为 ASCII 短名）
- 字段：`name`（必填）/ `purpose`（用途，可为空）/ `url`（地址，**可为空**，为空表示不公开）
- 构建期排序（`build/data.rs` 的 `sort_projects`，按项目名升序）；运行期过滤在 `ts/filter.ts` 的 `matchesQuery`：关键字为空列出全部，否则对**项目名**做大小写不敏感子串匹配
- 项目页对地址为空的词条以灰色「地址不公开」占位（见 `build/util.rs` 的 `projects_page`）；非空地址渲染为新标签页外链
- 字段与示例见 `projects/README.md`
- 校验流程：`cargo test`（`tests/build_data.rs` 的 `sort_projects` 用例）→ `clippy` / `fmt` → `npm run build; cargo build --release` → 本地预览 `/projects/`（服务目录 `webpage/dist`）


## 新增政策文件（外部文件转写）

把外部内容（政策文件、公文、标准、规范等）转写成书里的章节时（现有例子：`mdbooks/HealthcareIndustry/src/政策法规/`），**必须在该文件的第一行用引用块记录来源**，再写标题与正文：

- 网页：`> 此文件转写自<来源名称>：<url>`
  例：`> 此文件转写自中国政府网：<https://www.gov.cn/zhengce/zhengceku/202511/content_7047018.htm>`
- PDF / 图片 OCR：`> 此文件是基于<来源>的 PDF 进行 OCR 所得`
  例：`> 此文件是基于互联网上所查询所得的[PDF](https://www.cdhfct.com/uploadfile/file/20260409/20260409055642_97467.pdf)进行OCR所得`

来源尽量写成**可点击的链接**（尖括号自动链接 `<url>`，或 Markdown 链接 `[标题](url)`），方便一键回到原文。

理由：这类章节是**转述**而非原创，读者需要能回溯到原文核对内容、版本与时效；来源一旦丢失就无法核对。

其余要点（元信息逐项列出、照抄原文用词不改写、条款序号保留原文格式、登记 `src/SUMMARY.md`）见 `.agents/skills/mdbookwrite/`（可用 `mdbookwrite` skill 加载）。


## 在 mdbook 里画图（Mermaid）

用 `mdbook-mermaid` 在 mdbook 章节里画流程图 / 时序图等：

- 正文写法：用 ` ```mermaid ` 围栏代码块，内容为 Mermaid 语法（如 `graph TD; A-->B;`）
- 某本书首次启用：在仓库根执行 `mdbook-mermaid install mdbooks/<书名>`，它会
  - 往该书 `book.toml` 写入 `[preprocessor.mermaid] command = "mdbook-mermaid"` 与 `[output.html] additional-js = ["mermaid.min.js", "mermaid-init.js"]`
  - 在书目录生成 `mermaid.min.js` / `mermaid-init.js`（**生成物，已 gitignore、不入库**）
- 两处必须都有 `mdbook-mermaid`：
  - **本地**：`cargo install mdbook-mermaid`（本机 0.17.1，用 `mdbook-mermaid --version` 核对）；本地构建前若缺这两个 js，重新跑一次 `mdbook-mermaid install mdbooks/<书名>` 生成即可
  - **CI**：`.github/workflows/deploy.yml` 装 `mdbook-mermaid@0.17.1`，并在 `cargo build` 前对每本声明了 `[preprocessor.mermaid]` 的书运行 `mdbook-mermaid install` 重新生成 js（因 js 不入库）
- 深浅色主题跟随由 `mermaid-init.js` 处理，无需改动；新增用图的书无需改 CI（CI 按 `book.toml` 自动识别）
- 校验：`mdbook build mdbooks/<书名> --dest-dir <临时目录>` 或整站 `cargo build --release`，打开对应页看是否出图


## 构建与部署流水线

- 工作流：`.github/workflows/deploy.yml`，`push main` 或手动 `workflow_dispatch` 触发
- 步骤：checkout → `actions/setup-node@v7`（Node 24，缓存 npm；v7 的 action 运行时是 node24，v4 还用 Node 20 会出弃用 warning）→ `npm ci` → `npm run build` + `npm test` → 装 Rust 工具链（不再需要 wasm32）→ `Swatinem/rust-cache` → 装 `mdbook@0.5.4` → 装 `mdbook-mermaid@0.17.1` → 对声明 `[preprocessor.mermaid]` 的书运行 `mdbook-mermaid install` 重新生成 `mermaid.min.js` / `mermaid-init.js` → `cargo build --release`（触发 `build.rs` 生成 `dist/`）→ `cargo test` → `configure-pages` → `upload-pages-artifact`（`path: webpage/dist`）→ `deploy-pages`
- **产物路径（硬编码在 CI 中）**：`webpage/dist`（由 `build.rs` 清空后重建）
- 仓库 `Settings → Pages → Source` 必须为 **GitHub Actions**
- 首屏传输实测（2026-12，本机 → GitHub Pages 日本节点）：首页 `index.html` 约 1 KB + 2 个 CSS；旧 Dioxus 版为 wasm 2.13 MB（gzip 560 KB）+ JS 14 KB，无缓存设备首访耗时 20 s 级

## 关键约束 / 已踩过的坑

1. **资源引用一律用站点根绝对路径**（`/assets/base.css`、`/assets/site.js`、`/books/<id>.html`）。`build.rs` 原样拷贝 `assets/` 到 `dist/assets/`，不做文件名 hash；页面位于 `/knowledge/index.html` 等子目录，只能用绝对路径。
2. **GitHub Pages 的 `Cache-Control` 固定为 `max-age=600`（实测 html / js / wasm 都是）**，无法自定义。也就是说「有缓存」只有 10 分钟有效期；首访快不快取决于产物体积——这正是本站从 Dioxus(wasm) 改为纯静态 HTML 的原因。
3. **`webpage/` 目录内不允许存在 `.git`**。它历史上是一个嵌套仓库，会被当作 gitlink（submodule），导致 CI checkout 后目录为空、构建失败；已删除，不要重新 `git init`。
4. **不要再引入前端框架 / wasm**。三个内页只有搜索、标签筛选、计数与「?」浮层，全部在 `ts/site.ts`（约 150 行）里，打成 3 KB 的 `site.js`；首页不引任何 JS。
5. Windows 下不要依赖 `cd dir && cargo ...` 前缀（中文路径会导致 `cd` 失效），统一用 `--manifest-path` 或绝对路径。
6. **`build.rs` 会先 `remove_dir_all(dist)` 再整站重建**：`webpage/dist/` 是纯生成物（已 gitignore），不要手工放文件进去。
7. `webpage/assets/site.js` 是 `npm run build` 的产物（已 gitignore、不入库）；CI 与本地都必须先 `npm run build` 再 `cargo build`（否则 `build.rs` 会 `cargo:warning` 提示缺 site.js）。
8. 内容清单 `books/manifest.toml` / `mdbooks/manifest.toml` 的 `id` 建议显式给出 ASCII 短名：中文文件名自动推导出的别名不稳定，会导致线上 URL 变化。
9. **游戏卡片只用 `GameEntry` 里那套字段**（`webpage/build/data.rs`）：`priority` / `play_status` / `role_fit` 是枚举，`hours_band` 走 `parse_hours_band` 校验（写错 = 解析告警 = `cargo test` 变红）；机制标签是自由词表，由卡片数据聚合进筛选栏（`build/util.rs::game_facets`），**没有硬编码清单**。旧的 8 个樱井标签与 `release_date` / `rating` / `review` 已随 2026-12 改造删除，别再写回 `card.toml`。
10. **mdbook 用图（Mermaid）的两个前置条件都要满足**：① `mdbook-mermaid` 预处理器在 PATH；② 书目录下有 `mermaid.min.js` / `mermaid-init.js`（`mdbook-mermaid install` 的生成物，已 gitignore、**不入库**）。缺①时，声明了 `[preprocessor.mermaid]` 的书会被 mdbook 以**报错**中断（除非加 `optional = true` 降级为告警，但那样图不渲染），进而被 `build.rs` 跳过、该书整本不上线；缺②时 `additional-js` 找不到文件同样构建失败。故本地克隆后需 `cargo install mdbook-mermaid` 并跑一次 `mdbook-mermaid install mdbooks/<书名>`；CI 已自动安装并在构建前重新生成 js。`mdbook-mermaid` 版本需与本地一致（0.17.1），生成的 js 与版本绑定。另：`build.rs` 只为源码里出现 ```` ```mermaid ```` 的书保留 mermaid 脚本，其余书会剥离（每页省约 775 KB gzip）。

## 编码规范

遵循 `.agents/skills/rustweb/` 下的规范（可用 `rustweb` skill 加载）：

- 中文注释；内部注释说明**为什么**；公开项写文档注释；文档注释中 `<xxx>` 之类内容用反引号包裹，避免 rustdoc 告警
- 模块单一职责，按功能拆分，公用逻辑下沉到独立模块（`build/util.rs` 纯函数可被 `tests/` 用 `#[path]` 复用测试）
- Rust 依赖一律用 `cargo add` 添加（`build-dependencies` / `--dev`）；npm 依赖用 `npm install --save-dev`，不手改清单
- Rust 单测放 `webpage/tests/`（集成测试），命名 `test_<模块>_should_<预期行为>`；TS 单测在 `ts/filter.test.ts`（`node:test`），用中文测试名
- TypeScript `strict` 打开（`tsconfig.json`）；`ts/` 里 import 带 `.ts` 扩展名（Node 原生跑 .ts 的要求，esbuild 同样能解析）
- `build.rs` 的 HTML 拼接一律经 `escape_html`；搜索 / 筛选语义只能有一份（`ts/filter.ts`），不要在 `site.ts` 里另写一遍

## 开发流程

1. 改 TS 时：`cd webpage; npm run typecheck`（`tsc --noEmit`）→ `npm test`
2. `cargo check --manifest-path webpage/Cargo.toml` 快速验证类型
3. 编写 / 更新测试并 `cargo test --manifest-path webpage/Cargo.toml`
4. `cargo clippy --manifest-path webpage/Cargo.toml --all-targets -- -D warnings` 清零告警
5. `cd webpage; npm run build; cargo build --release` 生成本地站点（`webpage/dist/`）
6. `uv run --no-project python -m http.server 8088 --directory webpage/dist` 起服务人工验证
7. `git push origin main`，确认 Actions 绿色且线上可访问
