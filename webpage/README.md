# webpage

个人主页的**纯静态站点**：`build.rs` 在构建期把内容源渲染成 HTML，交互逻辑用 TypeScript 写、
经 esbuild 打包成单个 `assets/site.js`。产物在 `webpage/dist/`，没有 wasm、没有前端框架、首页零 JS。

## 结构

```
webpage/
├── build.rs           # 构建脚本（站点生成器）：读内容源 → 渲染 dist/ 整站
├── build/util.rs      # 纯函数：转义 / 标识 / 页面模板 / 按钮注入 / defer_scripts
├── build/data.rs      # TOML 数据模型与读取、构建期排序
├── build/tags.rs      # 游戏 8 个标签（硬编码、已锁定）
├── ts/filter.ts       # 过滤语义纯函数（关键字 / 标签 OR），与旧前端规则一致
├── ts/filter.test.ts  # node:test 单测（Node 原生跑 .ts）
├── ts/site.ts         # DOM 入口：搜索过滤、计数、? 浮层（esbuild 打包）
├── tsconfig.json      # strict、noEmit（emit 由 esbuild 负责）
├── package.json       # npm scripts：build / typecheck / test
├── assets/            # base.css + 每页一个 CSS + 站点图标
├── assets/site.js     # esbuild 产物（gitignore）
├── dist/              # 整站产物（gitignore）：页面 HTML + books/ + assets/
├── tests/build_util.rs# 构建脚本纯逻辑（HTML 注入 / 页面模板）的集成测试
├── tests/build_data.rs# 数据读取 / 排序 / 标签不变量的集成测试
└── src/lib.rs         # 仅用于满足 Cargo「至少需要一个 target」
```

## 内容从哪来

内容源在仓库根：`books/`（单篇 Markdown）、`mdbooks/`（mdbook 工程）、`games/`（一个游戏一个 TOML）、
`projects/`（一个项目一个 TOML）。`build.rs` 在编译期：

1. `books/*.md` → `dist/books/<id>.html`；`mdbooks/` → `mdbook build` 到 `dist/books/<id>/`；
2. 渲染 5 个页面：`dist/index.html`、`dist/knowledge/index.html`、`dist/games/index.html`、
   `dist/projects/index.html`、`dist/404.html`（条目顺序在构建期排好）；
3. 书籍静态页在 `<body>` 后注入右下角「返回知识库 / 返回主页」按钮组；mdbook 产物还会给同步
   `<script src>` 加 `defer`，并对没有 ```` ```mermaid ```` 图的书剥离 mermaid 脚本；
4. 把 `assets/` 整棵拷进 `dist/assets/`。

`build.rs` 需要 PATH 中有 `mdbook`（本地 v0.5.4）；用了 mermaid 的书还需 `mdbook-mermaid`（本地 v0.17.1）。

## 常用命令

```bash
# 前端（在 webpage/ 下）
npm ci                             # 首次安装 node 依赖（typescript / esbuild / @types/node）
npm run build                      # tsc --noEmit + esbuild → assets/site.js
npm test                           # node --test ts/*.test.ts（纯函数单测）

# Rust 构建脚本
cargo test                         # 构建脚本 + 集成测试
cargo clippy --all-targets -- -D warnings
cargo fmt
cargo build --release              # 触发 build.rs，生成 dist/
```

预览：

```bash
uv run --no-project python -m http.server 8088 --directory webpage/dist
# 打开 http://localhost:8088/ 、/knowledge/ 、/games/ 、/projects/
```

> 顺序要求：`npm run build` 必须在 `cargo build` 之前（`build.rs` 会把 `assets/site.js` 拷进 `dist/assets/`）。
> `build.rs` 会先清空 `dist/` 再重建，不要手工往里放文件。
