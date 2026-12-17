//! `build.rs` 使用的纯工具函数（只依赖标准库）。
//!
//! 本模块同时被构建脚本（`build.rs`）与集成测试（`tests/build_util.rs`）复用，
//! 因此这里只放不触碰文件系统的纯逻辑：HTML 转义、ASCII 标识、页面外壳与各页
//! 正文模板、mdbook 产物上的按钮注入 / 脚本 defer / mermaid 剥离。

use std::fmt::Write as _;

/// 转义 HTML 文本节点/属性中的特殊字符，避免标题等用户内容破坏页面结构。
pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// 由文件名/路径推导一个稳定的 ASCII 标识（URL 短名）。
///
/// 规则：保留 ASCII 字母与数字并统一小写，其余字符折叠为单个 `-`；
/// 若结果为空（例如纯中文文件名），则回退为基于内容哈希的 `book-<hash>`，
/// 以保证不同书籍之间不会互相覆盖，且每次构建结果一致。
pub fn ascii_id(raw: &str) -> String {
    let stem = std::path::Path::new(raw)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(raw);

    let mut slug = String::with_capacity(stem.len());
    let mut pending_dash = false;
    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            pending_dash = false;
        } else if !pending_dash {
            // 连续的非法字符只折叠成一个分隔符，避免出现 `a--b`
            slug.push('-');
            pending_dash = true;
        }
    }

    let trimmed = slug.trim_matches('-');
    if trimmed.is_empty() {
        format!("book-{:016x}", fnv1a(stem))
    } else {
        trimmed.to_string()
    }
}

/// FNV-1a 64 位哈希，用于为无语义可用的名称生成稳定后缀。
fn fnv1a(input: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in input.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// 在 `haystack` 中查找 `needle`（ASCII 大小写不敏感），返回字节下标。
///
/// 仅用于定位 `<body`、`<script`、`</body>` 这类 ASCII 标记，按字节比较是安全的。
pub fn find_ignore_ascii_case(haystack: &str, needle: &str) -> Option<usize> {
    let hay = haystack.as_bytes();
    let pat = needle.as_bytes();
    if pat.is_empty() || pat.len() > hay.len() {
        return None;
    }
    (0..=hay.len() - pat.len()).find(|&start| {
        hay[start..start + pat.len()]
            .iter()
            .zip(pat)
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
    })
}

/// 站点图标的 `<link>` 片段（所有页面的 `<head>` 共用）。
pub fn favicon_links() -> &'static str {
    concat!(
        "<link rel=\"icon\" href=\"/assets/favicon.ico\">\n",
        "<link rel=\"icon\" type=\"image/png\" sizes=\"32x32\" href=\"/assets/favicon-32.png\">\n",
        "<link rel=\"apple-touch-icon\" sizes=\"180x180\" href=\"/assets/apple-touch-icon-180.png\">\n",
        "<link rel=\"icon\" type=\"image/png\" sizes=\"192x192\" href=\"/assets/icon-192.png\">\n",
    )
}

/// 组装完整 HTML 页面：`<!DOCTYPE html>` + `<head>`（字符集、视口、标题、图标、
/// `base.css` 与额外样式、可选模块脚本）+ `<body>` 内容。
///
/// `title` 会做 HTML 转义；`body_html` 由调用方负责已转义 / 已拼好的片段。
pub fn page_shell(
    title: &str,
    stylesheets: &[&str],
    script: Option<&str>,
    body_html: &str,
) -> String {
    let mut out = String::with_capacity(body_html.len() + 1024);
    out.push_str("<!DOCTYPE html>\n<html lang=\"zh-CN\">\n<head>\n");
    out.push_str("<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    let _ = writeln!(out, "<title>{}</title>", escape_html(title));
    out.push_str(favicon_links());
    out.push_str("<link rel=\"stylesheet\" href=\"/assets/base.css\">\n");
    for css in stylesheets {
        let _ = writeln!(
            out,
            "<link rel=\"stylesheet\" href=\"{}\">",
            escape_html(css)
        );
    }
    if let Some(src) = script {
        let _ = writeln!(
            out,
            "<script type=\"module\" src=\"{}\"></script>",
            escape_html(src)
        );
    }
    out.push_str("</head>\n<body>\n");
    out.push_str(body_html);
    out.push_str("\n</body>\n</html>\n");
    out
}

/// 主页：站点标题 + 一排排页面入口按钮 + 贴底声明（纯 HTML，零 JS、零 wasm）。
///
/// 入口指向三个内页的路径式 URL（`/knowledge/`、`/games/`、`/projects/`）。
pub fn home_page() -> String {
    let body = concat!(
        "<main class=\"home\">\n",
        "    <h1 class=\"home-title\">个人自用网站</h1>\n",
        "    <nav class=\"home-nav\">\n",
        "        <a class=\"home-button\" href=\"/knowledge/\">知识库</a>\n",
        "        <a class=\"home-button\" href=\"/games/\">游戏评价</a>\n",
        "        <a class=\"home-button\" href=\"/projects/\">项目</a>\n",
        "    </nav>\n",
        "    <footer class=\"home-footer\">此网站为自用网站，如有侵权联系删除。</footer>\n",
        "</main>",
    );
    page_shell("个人自用网站", &["/assets/home.css"], None, body)
}

/// 注入到静态页右下角的浮动导航按钮组：`返回主页` + `返回知识库`。
///
/// 之所以放在**右下角**而非左上角：书籍静态页（尤其 mdbook 产物）左上角是侧边栏目录/
/// 菜单栏，浮动按钮会遮挡内容；右下角基本是空白页脚区，不会挡住正文。
///
/// 两个按钮均使用 `target="_top"`，以便在书籍被 `iframe` 嵌入时也能让最外层窗口跳转。
/// 内联样式避免为静态页额外引入样式表请求。
pub fn nav_buttons_snippet(home_href: &str, knowledge_href: &str) -> String {
    format!(
        "<div style=\"position:fixed;right:16px;bottom:16px;z-index:2147483647;\
        display:flex;flex-direction:column;align-items:flex-end;gap:8px\">\
        <a href=\"{knowledge}\" target=\"_top\" style=\"{btn}\">← 返回知识库</a>\
        <a href=\"{home}\" target=\"_top\" style=\"{btn}\">← 返回主页</a></div>",
        btn = NAV_BUTTON_STYLE,
        knowledge = knowledge_href,
        home = home_href
    )
}

/// 浮动导航按钮的公共内联样式（靛蓝胶囊，与站点主题一致）。
const NAV_BUTTON_STYLE: &str = "display:inline-flex;align-items:center;gap:6px;\
    padding:8px 14px;border-radius:999px;background:#4f46e5;color:#fff;\
    font-family:system-ui,-apple-system,'Segoe UI','Microsoft YaHei',sans-serif;\
    font-size:14px;line-height:1;text-decoration:none;box-shadow:0 4px 14px rgba(0,0,0,.25)";

/// 把右下角导航按钮组注入到 HTML 页面。
///
/// **插入点紧跟 `<body ...>` 开标签**：这样按钮在 HTML 解析的最早阶段就进入 DOM，
/// 不会被 mdbook 放在 body 末尾的一串同步 `<script src>`（例如 2.6 MB 的
/// `mermaid.min.js`）拖到整本加载完才出现。找不到 `<body>` 时退回插到 `</body>`
/// 之前；再找不到则追加到末尾。
pub fn inject_nav_buttons(html: &str, home_href: &str, knowledge_href: &str) -> String {
    let snippet = nav_buttons_snippet(home_href, knowledge_href);
    if let Some(index) = find_body_open_end(html) {
        insert_at(html, index, &snippet)
    } else if let Some(index) = find_ignore_ascii_case(html, "</body>") {
        insert_at(html, index, &snippet)
    } else {
        let mut out = String::with_capacity(html.len() + snippet.len());
        out.push_str(html);
        out.push_str(&snippet);
        out
    }
}

/// 在 `html` 的 `index` 字节位置插入 `snippet`。
fn insert_at(html: &str, index: usize, snippet: &str) -> String {
    let mut out = String::with_capacity(html.len() + snippet.len());
    out.push_str(&html[..index]);
    out.push_str(snippet);
    out.push_str(&html[index..]);
    out
}

/// 找到 `<body ...>` 开标签结束（`>` 之后）的字节下标。
///
/// 仅匹配标签形式（`<body` 后紧跟空白、`>` 或 `/`），避免命中脚本字符串里的同名文本。
fn find_body_open_end(html: &str) -> Option<usize> {
    let bytes = html.as_bytes();
    let needle = b"<body";
    let mut i = 0;
    while i + needle.len() <= bytes.len() {
        if bytes[i..i + needle.len()].eq_ignore_ascii_case(needle) {
            let next = bytes.get(i + needle.len()).copied();
            let is_tag = matches!(
                next,
                Some(b'>') | Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'\r') | Some(b'/')
            );
            if is_tag {
                return html[i..].find('>').map(|rel| i + rel + 1);
            }
        }
        i += 1;
    }
    None
}

/// 给 HTML 中所有「外链 / 同步」的 `<script src=...>` 加上 `defer`。
///
/// mdbook 把 `book.js`、`highlight.js`、`mermaid.min.js`（2.6 MB）等同步脚本放在
/// `</body>` 前：浏览器解析到它们就要停下等下载与执行，正文与按钮会一直被推迟。
/// 加 `defer` 后解析不再被阻塞（脚本仍按文档顺序、在 `DOMContentLoaded` 前执行）。
///
/// 已有 `defer` / `async` 或 `type="module"`（默认即延迟）的标签保持原样；
/// 行内脚本（无 `src`）也保持原样。
pub fn defer_scripts(html: &str) -> String {
    let mut out = String::with_capacity(html.len() + 64);
    let mut cursor = 0usize;
    while let Some(start) =
        find_ignore_ascii_case(&html[cursor..], "<script").map(|rel| cursor + rel)
    {
        let Some(rel_end) = html[start..].find('>') else {
            break;
        };
        let tag_end = start + rel_end + 1; // 含 '>'
        let tag = &html[start..tag_end];
        let has_src = find_ignore_ascii_case(tag, "src=").is_some();
        let already_delayed = find_ignore_ascii_case(tag, "defer").is_some()
            || find_ignore_ascii_case(tag, "async").is_some()
            || find_ignore_ascii_case(tag, "module").is_some();
        if has_src && !already_delayed {
            // 在 '>' 之前插入 ` defer`
            out.push_str(&html[cursor..tag_end - 1]);
            out.push_str(" defer>");
        } else {
            out.push_str(&html[cursor..tag_end]);
        }
        cursor = tag_end;
    }
    out.push_str(&html[cursor..]);
    out
}

/// 移除 `src` 含 `needle` 的 `<script src=...></script>` 标签（整段删除）。
///
/// 用于给**没有用 mermaid 图**的书剥离 mdbook-mermaid 塞进去的 `mermaid.min.js` /
/// `mermaid-init.js` 引用（每页合计约 775 KB gzip）。
pub fn strip_script_tags_containing(html: &str, needle: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut cursor = 0usize;
    while let Some(start) =
        find_ignore_ascii_case(&html[cursor..], "<script").map(|rel| cursor + rel)
    {
        let Some(rel_end) = html[start..].find('>') else {
            break;
        };
        let tag_end = start + rel_end + 1;
        let tag = &html[start..tag_end];
        let hit = find_ignore_ascii_case(tag, needle).is_some()
            && find_ignore_ascii_case(tag, "src=").is_some();
        if hit {
            if let Some(close_rel) = find_ignore_ascii_case(&html[tag_end..], "</script>") {
                let close_end = tag_end + close_rel + "</script>".len();
                out.push_str(&html[cursor..start]);
                cursor = close_end;
                continue;
            }
        }
        out.push_str(&html[cursor..tag_end]);
        cursor = tag_end;
    }
    out.push_str(&html[cursor..]);
    out
}

/// 生成单篇 Markdown 文章的完整 HTML 页面，并在 `<body>` 后注入右下角导航按钮组。
///
/// `body_html` 应为已经转换好的正文 HTML 片段（不含 `<html>` 外壳）。
pub fn article_page(title: &str, body_html: &str, home_href: &str, knowledge_href: &str) -> String {
    let safe_title = escape_html(title);
    let mut out = String::with_capacity(body_html.len() + ARTICLE_CSS.len() + 256);
    out.push_str("<!DOCTYPE html>\n<html lang=\"zh-CN\">\n<head>\n");
    out.push_str("<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    out.push_str("<title>");
    out.push_str(&safe_title);
    out.push_str("</title>\n<style>");
    out.push_str(ARTICLE_CSS);
    out.push_str("</style>\n</head>\n<body>\n<article class=\"dx-article\">\n");
    // Markdown 正文若自带一级标题，就不再重复渲染标题，避免页面上出现两个 `<h1>`
    if !body_html.contains("<h1") {
        out.push_str("<h1>");
        out.push_str(&safe_title);
        out.push_str("</h1>\n");
    }
    out.push_str(body_html);
    out.push_str("\n</article>\n</body>\n</html>\n");
    inject_nav_buttons(&out, home_href, knowledge_href)
}

/// 文章页内联样式：深色、居中、适合长文阅读。
const ARTICLE_CSS: &str = concat!(
    ":root{color-scheme:dark}",
    "body{margin:0;background:#0f1116;color:#e8eaf0;",
    "font-family:system-ui,-apple-system,'Segoe UI','Microsoft YaHei',sans-serif;line-height:1.7}",
    ".dx-article{max-width:820px;margin:0 auto;padding:64px 20px 96px}",
    ".dx-article h1{font-size:1.9rem;margin:0 0 1.5rem}",
    ".dx-article h2{font-size:1.4rem;margin:2rem 0 1rem;border-bottom:1px solid #2a2f3a;padding-bottom:.3rem}",
    ".dx-article h3{font-size:1.15rem;margin:1.6rem 0 .8rem}",
    ".dx-article a{color:#8b8cf0}",
    ".dx-article pre{background:#171a21;border:1px solid #2a2f3a;border-radius:12px;",
    "padding:14px 16px;overflow:auto}",
    ".dx-article code{font-family:ui-monospace,SFMono-Regular,Consolas,monospace;font-size:.92em}",
    ".dx-article :not(pre)>code{background:#171a21;border-radius:6px;padding:.15em .4em}",
    ".dx-article blockquote{margin:1rem 0;padding:.4rem 1rem;border-left:3px solid #4f46e5;",
    "color:#9aa3b2}",
    ".dx-article table{border-collapse:collapse}",
    ".dx-article th,.dx-article td{border:1px solid #2a2f3a;padding:.4rem .7rem}",
);

// __PART_C__

/// 知识库页的一张书籍卡片。
///
/// `icon` 用文字符号（文章 📄 / mdbook 📘），符合「尽量少用图片」的原则。
pub struct BookCard<'a> {
    pub name: &'a str,
    pub intro: &'a str,
    pub url: &'a str,
    pub icon: &'a str,
}

/// 渲染知识库页：搜索框 + 书籍卡片网格（按 `cards` 给定顺序输出）。
///
/// 每张卡片带 `data-name`（小写书名，供 `site.js` 做大小写不敏感子串匹配）；
/// 无匹配时由 JS 切换 `.kb-empty` / `.kb-grid` 的 `hidden`。
pub fn knowledge_page(cards: &[BookCard]) -> String {
    let mut body = String::new();
    body.push_str("<main class=\"kb\">\n");
    body.push_str("    <header class=\"kb-topbar\">\n");
    body.push_str("        <a class=\"kb-back\" href=\"/\">← 返回主页</a>\n");
    body.push_str("        <h1 class=\"kb-title\">知识库</h1>\n");
    body.push_str("    </header>\n");
    body.push_str(
        "    <input class=\"kb-search\" type=\"search\" placeholder=\"输入书名快速搜索…\">\n",
    );
    body.push_str("    <p class=\"kb-empty\" hidden>没有找到匹配的书籍。</p>\n");
    body.push_str("    <div class=\"kb-grid\">\n");
    for card in cards {
        let _ = writeln!(
            body,
            "        <a class=\"book-card\" href=\"{}\" data-name=\"{}\">",
            escape_html(card.url),
            escape_html(&card.name.to_lowercase())
        );
        let _ = writeln!(
            body,
            "            <div class=\"book-card-icon\" aria-hidden=\"true\">{}</div>",
            escape_html(card.icon)
        );
        let _ = writeln!(
            body,
            "            <div class=\"book-card-title\">{}</div>",
            escape_html(card.name)
        );
        let _ = writeln!(
            body,
            "            <div class=\"book-card-intro\">{}</div>",
            escape_html(card.intro)
        );
        body.push_str("        </a>\n");
    }
    body.push_str("    </div>\n</main>");
    page_shell(
        "知识库 - 个人自用网站",
        &["/assets/knowledge.css"],
        Some("/assets/site.js"),
        &body,
    )
}

/// 项目页的一条项目词条。
pub struct ProjectRow<'a> {
    pub name: &'a str,
    pub purpose: &'a str,
    /// 项目地址；为空表示不公开，以灰色占位替代链接
    pub url: &'a str,
}

/// 渲染项目页：搜索框 + 项目列表（按 `rows` 给定顺序输出）。
pub fn projects_page(rows: &[ProjectRow]) -> String {
    let mut body = String::new();
    body.push_str("<main class=\"projects\">\n");
    body.push_str("    <header class=\"projects-topbar\">\n");
    body.push_str("        <a class=\"projects-back\" href=\"/\">← 返回主页</a>\n");
    body.push_str("        <h1 class=\"projects-title\">项目</h1>\n");
    body.push_str("    </header>\n");
    body.push_str("    <input class=\"projects-search\" type=\"search\" placeholder=\"输入项目名快速搜索…\">\n");
    body.push_str("    <p class=\"projects-empty\" hidden>没有找到匹配的项目。</p>\n");
    body.push_str("    <ul class=\"projects-list\">\n");
    for row in rows {
        let _ = writeln!(
            body,
            "        <li class=\"projects-item\" data-name=\"{}\">",
            escape_html(&row.name.to_lowercase())
        );
        let _ = writeln!(
            body,
            "            <div class=\"projects-name\">{}</div>",
            escape_html(row.name)
        );
        if !row.purpose.is_empty() {
            let _ = writeln!(
                body,
                "            <p class=\"projects-purpose\">{}</p>",
                escape_html(row.purpose)
            );
        }
        if row.url.is_empty() {
            body.push_str(
                "            <span class=\"projects-url projects-url-empty\">地址不公开</span>\n",
            );
        } else {
            let url = escape_html(row.url);
            let _ = writeln!(
                body,
                "            <a class=\"projects-url\" href=\"{url}\" target=\"_blank\" rel=\"noopener noreferrer\">{url}</a>"
            );
        }
        body.push_str("        </li>\n");
    }
    body.push_str("    </ul>\n</main>");
    page_shell(
        "项目 - 个人自用网站",
        &["/assets/projects.css"],
        Some("/assets/site.js"),
        &body,
    )
}

/// 游戏页筛选栏里的一个标签（英文原名 / 中文译名 / 「?」浮层说明）。
pub struct GameTagView<'a> {
    pub name: &'a str,
    pub zh: &'a str,
    pub desc: &'a str,
}

/// 游戏页的一条游戏评价。
pub struct GameRow<'a> {
    pub name: &'a str,
    pub score: Option<f32>,
    /// 非空的 `platform` / `status` / `release_date` / `rating` 用 ` · ` 拼接后的文案
    pub meta: Option<&'a str>,
    pub tags: &'a [String],
    pub review: &'a str,
}

/// 渲染游戏评价页：搜索栏 + 左侧标签筛选（默认全选）+ 右侧评价列表。
///
/// 游戏条目带 `data-name`（小写名称）与 `data-tags`（`|` 分隔的英文原名）；
/// 标签复选框带 `data-tag`；「?」浮层初始 `hidden`，以上均由 `site.js` 驱动。
pub fn games_page(tags: &[GameTagView], rows: &[GameRow]) -> String {
    let total = rows.len();
    let count_title = format!("当前筛选出 {total} 个，共 {total} 个");

    let mut body = String::new();
    body.push_str("<div class=\"games-page\">\n");
    body.push_str("    <main class=\"games\">\n");
    body.push_str("        <header class=\"games-topbar\">\n");
    body.push_str("            <a class=\"games-back\" href=\"/\">← 返回主页</a>\n");
    body.push_str("            <h1 class=\"games-title\">游戏评价</h1>\n");
    let _ = writeln!(
        body,
        "            <span class=\"games-count\" title=\"{}\">",
        escape_html(&count_title)
    );
    let _ = writeln!(
        body,
        "                <span class=\"games-count-shown\">{total}</span>"
    );
    body.push_str("                <span class=\"games-count-sep\">-</span>\n");
    let _ = writeln!(
        body,
        "                <span class=\"games-count-total\">{total}</span>"
    );
    body.push_str("            </span>\n");
    body.push_str("        </header>\n");
    body.push_str("        <input class=\"games-search\" type=\"search\" placeholder=\"输入游戏名快速搜索…\">\n");
    body.push_str("        <div class=\"games-body\">\n");
    body.push_str("            <aside class=\"games-filter\">\n");
    body.push_str("                <span class=\"games-filter-label\">标签筛选</span>\n");
    for tag in tags {
        body.push_str("                <div class=\"games-tag-row\">\n");
        body.push_str("                    <label class=\"games-tag\">\n");
        let _ = writeln!(
            body,
            "                        <input type=\"checkbox\" data-tag=\"{}\" checked>",
            escape_html(tag.name)
        );
        let _ = writeln!(
            body,
            "                        <span class=\"games-tag-name\">{}</span>",
            escape_html(tag.zh)
        );
        body.push_str("                    </label>\n");
        body.push_str("                    <button class=\"games-tag-help\" type=\"button\" title=\"查看英文原名与说明\" aria-expanded=\"false\">?</button>\n");
        body.push_str("                    <div class=\"games-tag-tip\" hidden>\n");
        let _ = writeln!(
            body,
            "                        <strong class=\"games-tag-tip-name\">{}</strong>",
            escape_html(tag.name)
        );
        let _ = writeln!(
            body,
            "                        <p class=\"games-tag-tip-desc\">{}</p>",
            escape_html(tag.desc)
        );
        body.push_str("                    </div>\n");
        body.push_str("                </div>\n");
    }
    body.push_str("            </aside>\n");
    body.push_str("            <section class=\"games-results\">\n");
    body.push_str("                <p class=\"games-empty\" hidden>没有找到匹配的游戏。</p>\n");
    body.push_str("                <ul class=\"games-list\">\n");
    for row in rows {
        let tags_joined = row.tags.join("|");
        let _ = writeln!(
            body,
            "                    <li class=\"games-item\" data-name=\"{}\" data-tags=\"{}\">",
            escape_html(&row.name.to_lowercase()),
            escape_html(&tags_joined)
        );
        body.push_str("                        <div class=\"games-head\">\n");
        let _ = writeln!(
            body,
            "                            <span class=\"games-name\">{}</span>",
            escape_html(row.name)
        );
        if let Some(score) = row.score {
            let _ = writeln!(
                body,
                "                            <span class=\"games-score\">{score}</span>"
            );
        }
        body.push_str("                        </div>\n");
        if let Some(meta) = row.meta {
            let _ = writeln!(
                body,
                "                        <p class=\"games-meta\">{}</p>",
                escape_html(meta)
            );
        }
        if !row.tags.is_empty() {
            body.push_str("                        <div class=\"games-badges\">\n");
            for tag in row.tags {
                let _ = writeln!(
                    body,
                    "                            <span class=\"games-badge\">{}</span>",
                    escape_html(tag)
                );
            }
            body.push_str("                        </div>\n");
        }
        let _ = writeln!(
            body,
            "                        <p class=\"games-review\">{}</p>",
            escape_html(row.review)
        );
        body.push_str("                    </li>\n");
    }
    body.push_str("                </ul>\n");
    body.push_str("            </section>\n");
    body.push_str("        </div>\n");
    body.push_str("    </main>\n");
    body.push_str("</div>");
    page_shell(
        "游戏评价 - 个人自用网站",
        &["/assets/games.css"],
        Some("/assets/site.js"),
        &body,
    )
}

/// 渲染 404 页面（GitHub Pages 对未知路径返回站点根的 `404.html`）。
///
/// 访问路径由一段内联脚本写入 `.nf-path`（无 JS 时占位为空，其余文案仍可读）。
pub fn not_found_page() -> String {
    let body = concat!(
        "<main class=\"nf\">\n",
        "    <p class=\"nf-code\">404</p>\n",
        "    <h1 class=\"nf-title\">页面不存在</h1>\n",
        "    <p class=\"nf-desc\">你访问的地址 <code class=\"nf-path\" id=\"nf-path\"></code> 找不到对应的内容。</p>\n",
        "    <a class=\"nf-home\" href=\"/\">返回主页</a>\n",
        "</main>\n",
        "<script>document.getElementById('nf-path').textContent = location.pathname;</script>",
    );
    page_shell(
        "页面不存在 - 个人自用网站",
        &["/assets/not_found.css"],
        None,
        body,
    )
}
