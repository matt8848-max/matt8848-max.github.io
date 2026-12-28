//! 构建脚本（站点生成器）：把仓库根下 `books/`、`mdbooks/`、`games/`、`projects/` 的内容
//! 汇总为**纯静态站点**，写入 `webpage/dist/`（即 GitHub Pages 的站点根）。
//!
//! 产物结构：
//! - `index.html`、`knowledge/index.html`、`games/index.html`、`projects/index.html`、`404.html`
//!   （由 `build/util.rs` 的页面模板渲染，条目顺序在构建期排好）；
//! - `books/<id>.html`（`books/*.md` 经 pulldown-cmark 转出）与 `books/<id>/`（`mdbook build` 产物）；
//! - `assets/`（`webpage/assets/` 整棵拷贝，含 `npm run build` 产出的 `site.js`）。
//!
//! 书籍静态页统一在 `<body>` 后注入右下角导航按钮组（保证按钮不被 body 末尾的
//! 同步脚本拖到最后才出现）；mdbook 产物还会给同步 `<script src>` 加 `defer`，
//! 并对没有 mermaid 图的书剥离 mdbook-mermaid 塞进去的 mermaid 脚本。

#[path = "build/data.rs"]
mod data;
#[path = "build/markdown.rs"]
mod markdown;
#[path = "build/util.rs"]
mod util;

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

/// 「返回主页」按钮指向的地址（本站为 GitHub Pages 用户根站点）。
const HOME_HREF: &str = "/";

/// 「返回知识库」按钮指向的地址。
const KNOWLEDGE_HREF: &str = "/knowledge/";

/// 汇总后用于渲染知识库页的书籍条目。
struct GenBook {
    name: String,
    intro: String,
    url: String,
    icon: &'static str,
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    // 仓库根目录：webpage/ 的上一级
    let repo_root = manifest_dir
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| manifest_dir.clone());

    let books_dir = repo_root.join("books");
    let mdbooks_dir = repo_root.join("mdbooks");
    let games_dir = repo_root.join("games");
    let projects_dir = repo_root.join("projects");
    let assets_dir = manifest_dir.join("assets");

    // 输入变化时重新运行本脚本
    for dir in [
        &books_dir,
        &mdbooks_dir,
        &games_dir,
        &projects_dir,
        &assets_dir,
    ] {
        println!("cargo:rerun-if-changed={}", dir.display());
    }

    let dist = manifest_dir.join("dist");
    // 清掉上一次的生成结果，避免已删除的内容在产物里残留
    let _ = std::fs::remove_dir_all(&dist);
    let dist_books = dist.join("books");

    let mut warnings: Vec<String> = Vec::new();

    let mut books = Vec::new();
    books.extend(build_articles(&books_dir, &dist_books, &mut warnings));
    books.extend(build_mdbooks(&mdbooks_dir, &dist_books, &mut warnings));
    // 知识库按书名升序（Rust 字符串序）——与旧前端 `search_books` 的排序一致
    books.sort_by(|a, b| a.name.cmp(&b.name));

    // 主页（纯 HTML，不引 site.js）
    write_page(&dist.join("index.html"), &util::home_page());

    // 知识库页
    let cards: Vec<util::BookCard> = books
        .iter()
        .map(|book| util::BookCard {
            name: &book.name,
            intro: &book.intro,
            url: &book.url,
            icon: book.icon,
        })
        .collect();
    write_page(
        &dist.join("knowledge").join("index.html"),
        &util::knowledge_page(&cards),
    );

    // 游戏评价页
    let mut games = data::load_games(&games_dir, &mut warnings);
    data::sort_games(&mut games);
    for game in &games {
        // 拆解页（`has_breakdown`）与 `notes` 的搭配：只告警，不阻断构建（编辑器里同样会提示）
        let notes_empty = game.notes.trim().is_empty();
        if game.priority == data::Priority::Main && !game.has_breakdown {
            warnings.push(format!(
                "游戏「{}」标记为主拆解，但没有拆解页：把 has_breakdown 打开",
                game.name
            ));
        }
        if game.has_breakdown && notes_empty {
            warnings.push(format!(
                "游戏「{}」开了拆解页（has_breakdown），但 notes 为空：拆解页会没有正文",
                game.name
            ));
        }
        if !game.has_breakdown && !notes_empty {
            warnings.push(format!(
                "游戏「{}」写了 notes 但没开拆解页（has_breakdown）：这段长文不会显示",
                game.name
            ));
        }
        if game.has_breakdown && game.is_cover_only() {
            warnings.push(format!(
                "游戏「{}」是覆盖项，has_breakdown 会被忽略（覆盖项没有拆解按钮）",
                game.name
            ));
        }
        // 长文本（Markdown）里引用的本地图片、以及封面，都要真的存在：缺了就是死图
        for name in card_asset_references(game) {
            if !games_dir.join(&game.id).join(&name).is_file() {
                warnings.push(format!(
                    "游戏「{}」引用了不存在的图片 {name}：应为 games/{}/{name}",
                    game.name, game.id
                ));
            }
        }
    }
    let game_cards: Vec<util::GameCard> = games.iter().map(util::GameCard::from_entry).collect();
    let game_facets = util::game_facets(&games);
    write_page(
        &dist.join("games").join("index.html"),
        &util::games_page(&game_facets, &game_cards),
    );
    // 拆解页：开了 `has_breakdown` 的非覆盖项卡片各生成一页 `/games/<id>/index.html`
    // （与封面 / 插图同目录；页面零 JS，右下角是「返回游戏列表 / 返回首页」浮动按钮）
    for card in &game_cards {
        if card.breakdown_url.is_empty() {
            continue;
        }
        write_page(
            &dist.join("games").join(&card.id).join("index.html"),
            &util::breakdown_page(card),
        );
    }
    // 游戏目录里的封面 / 证据图拷到 `dist/games/<id>/`（`card.toml` 是数据源，不进产物）
    copy_game_assets(&games_dir, &dist.join("games"), &mut warnings);

    // 项目页
    let mut projects = data::load_projects(&projects_dir, &mut warnings);
    data::sort_projects(&mut projects);
    let project_rows: Vec<util::ProjectRow> = projects
        .iter()
        .map(|project| util::ProjectRow {
            name: &project.name,
            purpose: &project.purpose,
            url: &project.url,
        })
        .collect();
    write_page(
        &dist.join("projects").join("index.html"),
        &util::projects_page(&project_rows),
    );

    // 404（GitHub Pages 对未知路径返回站点根的 404.html）
    write_page(&dist.join("404.html"), &util::not_found_page());

    // 静态资源：整棵拷贝 assets/（含 npm run build 产出的 site.js）
    copy_dir(&assets_dir, &dist.join("assets"));
    if !assets_dir.join("site.js").is_file() {
        warnings.push("未找到 assets/site.js：请先在 webpage/ 下执行 npm run build".to_string());
    }

    for message in &warnings {
        println!("cargo:warning={message}");
    }
}

/// 构建 `books/` 下的单篇 Markdown 文章。
fn build_articles(books_dir: &Path, dist_books: &Path, warnings: &mut Vec<String>) -> Vec<GenBook> {
    let mut manifest = data::load_manifest(&books_dir.join("manifest.toml"), warnings);
    data::sort_books(&mut manifest.book);
    let mut generated = Vec::with_capacity(manifest.book.len());

    // 配图等静态资源：Markdown 里用站点根绝对路径引用（`/books/images/xxx.png`），
    // 因此把 `books/` 下除 `.md` / `.toml` 以外的文件原样拷进 `dist/books/`。
    copy_book_assets(books_dir, dist_books, warnings);

    for entry in manifest.book {
        let md_path = books_dir.join(&entry.path);
        let id = book_id(&entry);
        let markdown = match std::fs::read_to_string(&md_path) {
            Ok(text) => text,
            Err(err) => {
                warnings.push(format!("读取 {} 失败：{err}", md_path.display()));
                continue;
            }
        };

        let body = markdown_to_html(&markdown);
        let html = util::article_page(&entry.name, &body, HOME_HREF, KNOWLEDGE_HREF);
        let out_file = dist_books.join(format!("{id}.html"));
        match write_file(&out_file, &html) {
            Ok(()) => generated.push(GenBook {
                name: entry.name,
                intro: entry.intro,
                url: format!("/books/{id}.html"),
                icon: "📄",
            }),
            Err(err) => warnings.push(format!("写入 {} 失败：{err}", out_file.display())),
        }
    }

    generated
}

/// 构建 `mdbooks/` 下的 mdbook 工程，并做 HTML 后处理（见 [`postprocess_mdbook_html`]）。
fn build_mdbooks(
    mdbooks_dir: &Path,
    dist_books: &Path,
    warnings: &mut Vec<String>,
) -> Vec<GenBook> {
    let mut manifest = data::load_manifest(&mdbooks_dir.join("manifest.toml"), warnings);
    data::sort_books(&mut manifest.book);
    let mut generated = Vec::with_capacity(manifest.book.len());

    for entry in manifest.book {
        let book_dir = mdbooks_dir.join(&entry.path);
        let id = book_id(&entry);
        let dest = dist_books.join(&id);
        match run_mdbook(&book_dir, &dest) {
            Ok(()) => {
                // 只有源码里真的出现 ```mermaid 的书才保留 mermaid 脚本（否则每页省 775 KB gzip）
                let has_mermaid = book_sources_use_mermaid(&book_dir.join("src"));
                postprocess_mdbook_html(&dest, has_mermaid, warnings);
                generated.push(GenBook {
                    name: entry.name,
                    intro: entry.intro,
                    url: format!("/books/{id}/index.html"),
                    icon: "📘",
                });
            }
            Err(err) => warnings.push(format!("构建 mdbook {} 失败：{err}", book_dir.display())),
        }
    }

    generated
}

/// 递归处理 mdbook 产出的所有 HTML：按需剥离 mermaid 脚本 → 给同步 `<script src>` 加
/// `defer` → 在 `<body>` 后注入导航按钮组。
fn postprocess_mdbook_html(dir: &Path, has_mermaid: bool, warnings: &mut Vec<String>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            postprocess_mdbook_html(&path, has_mermaid, warnings);
        } else if is_html(&path) {
            let Ok(html) = std::fs::read_to_string(&path) else {
                continue;
            };
            let mut out = html.clone();
            if !has_mermaid {
                out = util::strip_script_tags_containing(&out, "mermaid");
            }
            out = util::defer_scripts(&out);
            out = util::inject_nav_buttons(&out, HOME_HREF, KNOWLEDGE_HREF);
            if out != html {
                if let Err(err) = std::fs::write(&path, out) {
                    warnings.push(format!("处理 {} 失败：{err}", path.display()));
                }
            }
        }
    }
}

/// 一本书的 Markdown 源里是否出现过 ```` ```mermaid ```` 代码块（决定是否保留 mermaid 脚本）。
fn book_sources_use_mermaid(src_dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(src_dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if book_sources_use_mermaid(&path) {
                return true;
            }
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
        {
            if let Ok(text) = std::fs::read_to_string(&path) {
                if text.contains("```mermaid") {
                    return true;
                }
            }
        }
    }
    false
}

/// 调用外部 `mdbook` 命令把 `book_dir` 构建到 `dest`。
///
/// `mdbook` 需在 PATH 中可用：本地已安装，CI 由 `taiki-e/install-action` 安装。
fn run_mdbook(book_dir: &Path, dest: &Path) -> Result<(), String> {
    if !book_dir.join("book.toml").is_file() {
        return Err(format!("{} 下缺少 book.toml", book_dir.display()));
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }

    let output = Command::new("mdbook")
        .arg("build")
        .arg(book_dir)
        .arg("--dest-dir")
        .arg(dest)
        .output()
        .map_err(|err| format!("无法执行 mdbook（{err}）"))?;

    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

/// 判断路径是否为 `.html` 文件。
fn is_html(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("html"))
}

/// 把 Markdown 转换为 HTML 片段（启用表格、删除线、任务列表）。
fn markdown_to_html(markdown: &str) -> String {
    use pulldown_cmark::{html, Options, Parser};

    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);

    let parser = Parser::new_ext(markdown, options);
    let mut out = String::with_capacity(markdown.len() * 2);
    html::push_html(&mut out, parser);
    out
}

/// 递归拷贝 `books/` 下的静态资源（配图等）到 `dist/books/`。
///
/// 跳过 Markdown（由 [`build_articles`] 渲染成 `<id>.html`）与 TOML（清单不是内容），
/// 其余文件按原相对目录拷贝，保留 `images/xxx.png` 这样的层级。
fn copy_book_assets(from: &Path, to: &Path, warnings: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(from) else {
        return;
    };
    for entry in entries.flatten() {
        let src = entry.path();
        let Some(name) = src.file_name() else {
            continue;
        };
        let dst = to.join(name);
        if src.is_dir() {
            copy_book_assets(&src, &dst, warnings);
            continue;
        }
        let ext = src
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or_default();
        if ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("toml") {
            continue;
        }
        if let Err(err) = write_binary(&src, &dst) {
            warnings.push(format!("拷贝 {} 失败：{err}", src.display()));
        }
    }
}

/// 二进制拷贝文件（自动创建父目录）；与 `write_file` 分开是因为 `std::fs::copy`
/// 能保留文件内容与权限，且不必先把图片读进内存。
fn write_binary(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::copy(from, to).map(|_| ())
}

/// 收集卡片引用到的本地图片文件名：封面 + 长文本（Markdown）里写的图片（去重）。
///
/// 只在构建期用来做「缺图」告警；外链图片（`http(s)://`）不算本地文件。
fn card_asset_references(game: &data::GameEntry) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    push_unique_name(&mut names, &game.cover);
    for text in [
        &game.one_line_observation,
        &game.limitation,
        &game.honesty_note,
        &game.notes,
    ] {
        for name in markdown::local_image_targets(text) {
            push_unique_name(&mut names, &name);
        }
    }
    for point in &game.interview_points {
        for name in markdown::local_image_targets(point) {
            push_unique_name(&mut names, &name);
        }
    }
    names
}

/// 往图片名列表里追加一个不重复的名字；空串忽略。
fn push_unique_name(names: &mut Vec<String>, name: &str) {
    let name = name.trim();
    if !name.is_empty() && !names.iter().any(|existing| existing == name) {
        names.push(name.to_string());
    }
}

/// 把每个游戏目录里的静态资源（封面、证据图等）拷到 `dist/games/<id>/`。
///
/// `card.toml` 是数据源不进产物；其它文件按原文件名拷贝，页面用
/// `/games/<id>/cover.jpg` 这样的站点根绝对路径引用。
fn copy_game_assets(games_dir: &Path, dist_games: &Path, warnings: &mut Vec<String>) {
    let Ok(dirs) = std::fs::read_dir(games_dir) else {
        return;
    };
    for dir in dirs.flatten() {
        let game_dir = dir.path();
        if !game_dir.is_dir() {
            continue;
        }
        let Some(id) = game_dir.file_name() else {
            continue;
        };
        let out_dir = dist_games.join(id);
        let Ok(files) = std::fs::read_dir(&game_dir) else {
            continue;
        };
        for file in files.flatten() {
            let src = file.path();
            if !src.is_file() {
                continue;
            }
            let is_card = src
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.eq_ignore_ascii_case("card.toml"));
            if is_card {
                continue;
            }
            let Some(name) = src.file_name() else {
                continue;
            };
            if let Err(err) = write_binary(&src, &out_dir.join(name)) {
                warnings.push(format!("拷贝 {} 失败：{err}", src.display()));
            }
        }
    }
}

/// 计算书籍的 URL 短名：优先使用清单里的 `id`，否则由 `path` 推导。
fn book_id(entry: &data::BookEntry) -> String {
    match entry.id.as_deref() {
        Some(id) if !id.is_empty() => id.to_string(),
        _ => util::ascii_id(&entry.path),
    }
}

/// 写页面文件；失败直接 panic（构建期必须保证站点完整生成）。
fn write_page(path: &Path, contents: &str) {
    if let Err(err) = write_file(path, contents) {
        panic!("写入 {} 失败：{err}", path.display());
    }
}

/// 写文件（自动创建父目录）。
fn write_file(path: &Path, contents: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, contents)
}

/// 递归拷贝目录（`assets/` → `dist/assets/`）。
fn copy_dir(from: &Path, to: &Path) {
    let Ok(entries) = std::fs::read_dir(from) else {
        return;
    };
    for entry in entries.flatten() {
        let src = entry.path();
        let Some(name) = src.file_name() else {
            continue;
        };
        let dst = to.join(name);
        if src.is_dir() {
            copy_dir(&src, &dst);
        } else if let Some(parent) = dst.parent() {
            let _ = std::fs::create_dir_all(parent);
            let _ = std::fs::copy(&src, &dst);
        }
    }
}
