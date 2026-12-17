---
title: "静态站点（build.rs + TypeScript）构建与 GitHub Pages 部署"
---

# 静态站点 → GitHub Pages

本仓库 `webpage/` 的产物是**纯静态文件**（HTML + CSS + 一个 `site.js`），由 `build.rs` 生成到 `webpage/dist/`。
不再使用 wasm / Dioxus / dx。

## 版本基线

| 组件 | 版本 |
|---|---|
| node / npm | 26.x / 11.x（CI 用 Node 24） |
| typescript | 7.0.x（仅类型检查 `tsc --noEmit`） |
| esbuild | 0.28.x（打包 `ts/site.ts` → `assets/site.js`） |
| rustc / cargo | 1.100.0 stable（不需要 wasm32 target） |
| mdbook / mdbook-mermaid | 0.5.4 / 0.17.1 |

## 本地构建

```bash
cd webpage
npm ci
npm run build          # tsc --noEmit + esbuild → assets/site.js
npm test               # node --test ts/*.test.ts
cargo build --release  # 触发 build.rs：渲染 dist/ 整站（含 mdbook 调用、assets 拷贝）
```

产物目录：`webpage/dist/`（`build.rs` 每次先清空再重建）。

## 产物结构

```
dist/
├── index.html                 # 主页（零 JS，约 1 KB）
├── knowledge/index.html       # 知识库（搜索框 + 书籍卡片，带 data-name）
├── games/index.html           # 游戏评价（标签筛选 + 列表 + 计数 + ? 浮层）
├── projects/index.html        # 项目
├── 404.html                   # GitHub Pages 对未知路径返回它
├── assets/                    # base.css + 每页 CSS + 站点图标 + site.js（约 3 KB）
└── books/<id>.html|/<id>/     # 单篇文章 / mdbook 产物（注入返回按钮组）
```

要点：
- 页面一律用站点根绝对路径引用 `/assets/...`；资源不做 hash（`build.rs` 原样拷贝）。
- 书籍静态页的浮动按钮组紧跟 `<body>` 注入（否则会被 mdbook 放在 body 末尾的同步脚本拖到最后）；
  mdbook 产物另外给同步 `<script src>` 加 `defer`，并对没有 ```` ```mermaid ```` 的书剥离 mermaid 脚本（每页省约 775 KB gzip）。
- 排序在构建期完成；`ts/` 运行期只切换 `hidden`、更新计数与「?」浮层。

## GitHub Pages 部署配方

```yaml
permissions:
  contents: read
  pages: write
  id-token: write

concurrency:
  group: pages

jobs:
  build:
    runs-on: ubuntu-latest
    defaults:
      run:
        working-directory: webpage
    steps:
      - uses: actions/checkout@v7
      - uses: actions/setup-node@v4
        with:
          node-version: "24"
          cache: npm
          cache-dependency-path: webpage/package-lock.json
      - run: npm ci
      - run: |
          npm run build
          npm test
      - uses: dtolnay/rust-toolchain@stable
      - uses: Swatinem/rust-cache@v2
        with:
          workspaces: webpage -> target
      - run: cargo build --release
      - run: cargo test
      - uses: actions/configure-pages@v6
      - uses: actions/upload-pages-artifact@v5
        with:
          path: webpage/dist    # 仓库根相对路径
  deploy:
    needs: build
    runs-on: ubuntu-latest
    environment:
      name: github-pages
      url: ${{ steps.deployment.outputs.page_url }}
    steps:
      - id: deployment
        uses: actions/deploy-pages@v5
```

前置条件：仓库 `Settings → Pages → Source` 必须选择 **GitHub Actions**，否则 `configure-pages` 会报 “Get Pages site failed”。

## 常见坑

1. **GitHub Pages 的 `Cache-Control` 固定 `max-age=600`**（html / js / wasm 实测一致），无法自定义；
   所以「有缓存」只有 10 分钟，首访体验取决于产物体积（首页 ~1 KB vs 旧 wasm 560 KB gzip）。
2. **`npm run build` 必须在 `cargo build` 之前**：`build.rs` 会把 `assets/site.js` 拷进 `dist/assets/`。
3. **应用位于子目录时**：`defaults.run.working-directory` 用子目录，但 `upload-pages-artifact` 的 `path` 必须写**仓库根相对**路径。
4. **子目录内残留 `.git`**：会让该目录在父仓库中变成 gitlink（submodule），CI `checkout` 后目录为空，构建必然失败；先确认没有独立 `.git`。
5. **404**：多页静态站点由站点根 `404.html` 兜底（真实 404 状态码）；不要再用 SPA 直链刷新那一套。

## 历史（Dioxus 方案，已弃用）

此前 `webpage/` 是 Dioxus 0.7 web/wasm SPA（`dx build --release --platform web`，产物
`target/dx/webpage/release/web/public`，wasm 2.13 MB / gzip 560 KB + JS 14 KB，慢网络首访 20 s 级）。
由于站点只有搜索 / 筛选 / 浮层等轻交互，已改为 `build.rs` 静态生成 + TypeScript（esbuild）方案，
不再需要 `dx` 与 `wasm32` target。旧的 Dioxus 笔记（`base_path`、资源 hash 跨环境不一致、
`HashHistory` 规避 SPA 回退）仍作为知识保留，但与本仓库当前流水线无关。
