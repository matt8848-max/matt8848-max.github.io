//! `build.rs` 使用的纯工具函数（不触碰文件系统）。
//!
//! 本模块同时被构建脚本（`build.rs`）、集成测试（`tests/build_util.rs`）与本地编辑器
//! 预览复用，因此这里只放纯逻辑：HTML 转义、ASCII 标识、页面外壳与各页正文模板、
//! 游戏卡片模板（含长文本的 Markdown 渲染，见 [`crate::markdown`]）、mdbook 产物上的
//! 按钮注入 / 脚本 defer / mermaid 剥离。

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::data::{GameEntry, HoursBand, PlayStatus, Priority, RoleFit};
use crate::markdown;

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

/// 右下角浮动导航按钮组：`links` 按给定顺序**自上而下**渲染（每项 `(href, 文案)`）。
///
/// 之所以放在**右下角**而非左上角：书籍静态页（尤其 mdbook 产物）左上角是侧边栏目录 /
/// 菜单栏，浮动按钮会遮挡内容；右下角基本是空白页脚区，不会挡住正文。书本页、拆解页共用
/// 这一套（只是链接不同）。
///
/// 按钮都带 `target="_top"`，以便页面被 `iframe` 嵌入时也能让最外层窗口跳转；
/// 内联样式避免为静态页额外引入样式表请求。
pub fn floating_nav_snippet(links: &[(&str, &str)]) -> String {
    let mut out = String::from(
        "<div style=\"position:fixed;right:16px;bottom:16px;z-index:2147483647;\
        display:flex;flex-direction:column;align-items:flex-end;gap:8px\">",
    );
    for (href, label) in links {
        let _ = write!(
            out,
            "<a href=\"{}\" target=\"_top\" style=\"{NAV_BUTTON_STYLE}\">{}</a>",
            escape_html(href),
            escape_html(label)
        );
    }
    out.push_str("</div>");
    out
}

/// 书籍静态页右下角的浮动按钮组：`返回知识库` 在上、`返回主页` 在下。
pub fn nav_buttons_snippet(home_href: &str, knowledge_href: &str) -> String {
    floating_nav_snippet(&[(knowledge_href, "← 返回知识库"), (home_href, "← 返回主页")])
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
    // 文章配图：限宽居中，避免窄屏被图片撑破
    ".dx-article img{display:block;max-width:100%;height:auto;margin:1rem auto;border-radius:12px}",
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

/// 游戏页筛选栏里的一组 facet（一组复选框）。
///
/// 条目的 `data-<key>` 用 `|` 分隔多个值；勾选是对该属性的 OR 匹配，组与组之间是 AND。
pub struct GameFacet {
    /// 组名，对应条目上的 `data-<key>`（`mechanism` / `role` / `priority`）
    pub key: &'static str,
    /// 分组标题
    pub title: &'static str,
    /// 该组的可选项（`data-value` 与显示文字相同）
    pub values: Vec<String>,
}

/// 游戏卡片视图：构建期从 [`GameEntry`] 整理好，供 [`game_card`] 直接渲染。
///
/// 字段全部自有，方便 `build.rs` 与本地编辑器各自组装；`data` 是原样输出到 `<li>` 上的
/// `data-*` 属性列表（属性名不含 `data-` 前缀，值为空则整个属性不输出）。
#[derive(Debug, Default)]
pub struct GameCard {
    /// 稳定标识（锚点 `game-<id>`、封面与证据图的 URL 前缀）
    pub id: String,
    pub name: String,
    pub name_en: String,
    /// 优先级徽章文字（主拆解 / 补充案例 / 覆盖）
    pub priority_label: String,
    /// 优先级样式后缀：main / extra / cover
    pub priority_class: &'static str,
    /// 覆盖项：弱化样式、不展开
    pub cover_only: bool,
    /// 封面 URL；空串表示不渲染图片
    pub cover_url: String,
    /// 折叠态一行：岗位 · 状态 · 时长 · 完成度
    pub folded_meta: String,
    /// 机制标签：折叠态最多显示前 3 个，其余折成 `+N`
    pub mechanism_tags: Vec<String>,
    /// 一句话观察（Markdown；折叠态用去标记的纯文本 2 行截断，展开态渲染全文）
    pub observation: String,
    /// 展开态「字段：值」列表；值为空的项跳过
    pub facts: Vec<(String, String)>,
    /// 评分（展开态弱化显示；`None` 不渲染）
    pub score: Option<f32>,
    /// 限制 / 代价（Markdown，仅展开态）
    pub limitation: String,
    /// 诚实边界（Markdown；折叠态小 `i` 的 title 用纯文本，展开态醒目块）
    pub honesty: String,
    /// 证据链接：`标签|地址` 或纯地址
    pub evidence_links: Vec<String>,
    /// 拆解页 URL（`/games/<id>/index.html`）；空 = 这张卡没有拆解页（不显示「拆解 →」按钮）
    pub breakdown_url: String,
    /// 面试可讲点（每条都是 Markdown）
    pub interview_points: Vec<String>,
    /// 补充笔记（Markdown 长文，仅展开态；空 = 不渲染）
    pub notes: String,
    /// 原样输出的 `data-*` 属性
    pub data: Vec<(String, String)>,
}

impl GameCard {
    /// 从 [`GameEntry`] 组装视图：折叠态 / 展开态要用的文案在这里一次算好。
    pub fn from_entry(game: &GameEntry) -> Self {
        // 搜索用的名称串：中英文名都算，`site.js` 只做大小写不敏感的子串匹配
        let name_lower = format!("{} {}", game.name, game.name_en)
            .trim()
            .to_lowercase();
        let status = game
            .play_status
            .map(|value| value.as_str().to_string())
            .unwrap_or_default();
        let role_joined = game
            .role_fit
            .iter()
            .map(|role| role.as_str())
            .collect::<Vec<_>>()
            .join("|");
        let data = vec![
            ("name".to_string(), name_lower),
            ("mechanism".to_string(), game.mechanism_tags.join("|")),
            ("role".to_string(), role_joined),
            ("priority".to_string(), game.priority.as_str().to_string()),
            ("status".to_string(), status.clone()),
            (
                "hours".to_string(),
                game.hours_band
                    .map(|value| value.band.as_str().to_string())
                    .unwrap_or_default(),
            ),
            ("completion".to_string(), game.completion.clone()),
            (
                "honesty".to_string(),
                if game.honesty_note.trim().is_empty() {
                    "false".to_string()
                } else {
                    "true".to_string()
                },
            ),
        ];

        let facts = vec![
            ("平台".to_string(), game.platform.clone()),
            (
                "年份".to_string(),
                game.year.map(|year| year.to_string()).unwrap_or_default(),
            ),
            ("岗位".to_string(), game.role_line().unwrap_or_default()),
            ("状态".to_string(), status),
            ("时长".to_string(), game.hours_text().unwrap_or_default()),
            ("完成度".to_string(), game.completion.clone()),
            ("难度".to_string(), game.difficulty_mode.clone()),
        ];

        // 封面按「相对游戏目录」写，URL 统一成站点根绝对路径（`/games/<id>/cover.jpg`）
        let cover_url = if game.cover.trim().is_empty() {
            String::new()
        } else {
            format!(
                "/games/{}/{}",
                game.id,
                game.cover.trim().trim_start_matches('/')
            )
        };

        // 拆解页由卡片上的开关（`has_breakdown`）控制；覆盖项不折叠，没有拆解按钮，故忽略该开关
        let breakdown_url = if game.has_breakdown && !game.is_cover_only() {
            format!("/games/{}/index.html", game.id)
        } else {
            String::new()
        };

        GameCard {
            id: game.id.clone(),
            name: game.name.clone(),
            name_en: game.name_en.clone(),
            priority_label: game.priority.badge().to_string(),
            priority_class: game.priority.class(),
            cover_only: game.is_cover_only(),
            cover_url,
            folded_meta: game.folded_meta().unwrap_or_default(),
            mechanism_tags: game.mechanism_tags.clone(),
            observation: game.one_line_observation.clone(),
            facts,
            score: game.score.map(|value| value as f32),
            limitation: game.limitation.clone(),
            honesty: game.honesty_note.trim().to_string(),
            evidence_links: game.evidence_links.clone(),
            breakdown_url,
            interview_points: game.interview_points.clone(),
            notes: game.notes.clone(),
            data,
        }
    }
}

/// 由全部卡片聚合出筛选栏的 facet 分组。
///
/// 顺序固定为：优先级（恒定出现）→ 游玩状态 → 岗位方向 → 机制标签 → 游玩时长。
/// 除优先级外，某组在所有卡片里都没人用时整组不渲染，避免侧栏出现「勾了也没用」的空组；
/// 枚举类分组按枚举声明顺序列出，机制标签按「出现次数降序 → 名称升序」列出。
pub fn game_facets(games: &[GameEntry]) -> Vec<GameFacet> {
    let mut facets = vec![GameFacet {
        key: "priority",
        title: "优先级",
        values: Priority::ALL
            .iter()
            .map(|priority| priority.as_str().to_string())
            .collect(),
    }];

    let statuses: Vec<String> = PlayStatus::ALL
        .iter()
        .filter(|status| games.iter().any(|game| game.play_status == Some(**status)))
        .map(|status| status.as_str().to_string())
        .collect();
    if !statuses.is_empty() {
        facets.push(GameFacet {
            key: "status",
            title: "游玩状态",
            values: statuses,
        });
    }

    let roles: Vec<String> = RoleFit::ALL
        .iter()
        .filter(|role| games.iter().any(|game| game.role_fit.contains(role)))
        .map(|role| role.as_str().to_string())
        .collect();
    if !roles.is_empty() {
        facets.push(GameFacet {
            key: "role",
            title: "岗位方向",
            values: roles,
        });
    }

    let mut mechanism_counts: BTreeMap<&str, usize> = BTreeMap::new();
    for game in games {
        for tag in &game.mechanism_tags {
            *mechanism_counts.entry(tag.as_str()).or_insert(0) += 1;
        }
    }
    let mut mechanism: Vec<(&str, usize)> = mechanism_counts.into_iter().collect();
    // 常被卡片用到的标签排前面；次数相同按名称（Rust 字符串序）保证构建可复现
    mechanism.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    if !mechanism.is_empty() {
        facets.push(GameFacet {
            key: "mechanism",
            title: "机制标签",
            values: mechanism
                .into_iter()
                .map(|(tag, _)| tag.to_string())
                .collect(),
        });
    }

    let hours: Vec<String> = HoursBand::ALL
        .iter()
        .filter(|band| {
            games
                .iter()
                .any(|game| game.hours_band.map(|value| value.band) == Some(**band))
        })
        .map(|band| band.as_str().to_string())
        .collect();
    if !hours.is_empty() {
        facets.push(GameFacet {
            key: "hours",
            title: "游玩时长",
            values: hours,
        });
    }

    facets
}

/// 渲染游戏评价页：搜索框 + 左侧 facet 筛选（默认全选）+ 右侧卡片列表。
///
/// 卡片带 `data-*`（由 [`GameCard::data`] 原样输出）；筛选复选框带 `data-facet`
/// （组名）与 `data-value`（取值），均由 `site.js` 驱动。
/// 渲染单张游戏卡片（`<li>…</li>`）。
///
/// 普通卡片用原生 `<details>/<summary>` 做折叠（不依赖 JS）；覆盖项不折叠、样式弱化。
/// 游戏页与本地编辑器预览共用这一份模板，保证编辑器里看到的与线上一致。
pub fn game_card(card: &GameCard) -> String {
    let mut out = String::new();
    let item_class = if card.cover_only {
        "games-item games-item-cover"
    } else {
        "games-item"
    };
    let _ = write!(
        out,
        "<li class=\"{item_class}\" id=\"game-{}\"",
        escape_html(&card.id)
    );
    for (key, value) in &card.data {
        if value.is_empty() {
            continue;
        }
        let _ = write!(out, " data-{}=\"{}\"", escape_html(key), escape_html(value));
    }
    out.push_str(">\n");

    if card.cover_only {
        out.push_str("  <div class=\"game-cover-item\">\n");
        push_card_cover_thumb(&mut out, card, "    ");
        out.push_str("    <div class=\"game-summary-main\">\n");
        push_card_brief(&mut out, card, "      ");
        out.push_str("    </div>\n");
        out.push_str("  </div>\n");
    } else {
        out.push_str("  <details class=\"game-card\">\n");
        out.push_str("    <summary class=\"game-summary\">\n");
        push_card_cover_thumb(&mut out, card, "      ");
        out.push_str("      <div class=\"game-summary-main\">\n");
        push_card_brief(&mut out, card, "        ");
        out.push_str("      </div>\n");
        out.push_str("    </summary>\n");
        out.push_str("    <div class=\"game-body\">\n");
        push_card_details(&mut out, card, "      ");
        out.push_str("    </div>\n");
        out.push_str("  </details>\n");
    }
    out.push_str("</li>");

    out
}

/// 折叠态共用的标题 / meta / 徽章 / 观察（覆盖项与可展开卡片都用这一套）。
fn push_card_brief(out: &mut String, card: &GameCard, indent: &str) {
    let _ = writeln!(out, "{indent}<div class=\"game-head\">");
    let _ = writeln!(
        out,
        "{indent}  <span class=\"game-name\">{}</span>",
        escape_html(&card.name)
    );
    if !card.name_en.is_empty() {
        let _ = writeln!(
            out,
            "{indent}  <span class=\"game-name-en\">{}</span>",
            escape_html(&card.name_en)
        );
    }
    let _ = writeln!(
        out,
        "{indent}  <span class=\"game-priority games-priority-{}\">{}</span>",
        card.priority_class,
        escape_html(&card.priority_label)
    );
    // 折叠态只用一个小「i」提示有边界：title 里放去标记的纯文本，别把 ** / - 露出来
    let honesty_plain = markdown::to_plain(&card.honesty);
    if !honesty_plain.is_empty() {
        let _ = writeln!(
            out,
            "{indent}  <span class=\"game-honesty-dot\" title=\"诚实边界：{}\" aria-label=\"有诚实边界说明\">i</span>",
            escape_html(&honesty_plain)
        );
    }
    if !card.cover_only && !card.breakdown_url.is_empty() {
        // 有拆解页就给出入口：同标签页跳到 `/games/<id>/index.html`（那边右下角有返回按钮）
        let _ = writeln!(
            out,
            "{indent}  <a class=\"game-breakdown\" href=\"{}\">拆解 →</a>",
            escape_html(&card.breakdown_url)
        );
    }
    if !card.cover_only {
        // 展开 / 收起提示：由 CSS 按 details[open] 切换，不占 JS
        let _ = writeln!(
            out,
            "{indent}  <span class=\"game-fold-hint\" aria-hidden=\"true\"><span class=\"when-closed\">展开</span><span class=\"when-open\">收起</span></span>"
        );
    }
    let _ = writeln!(out, "{indent}</div>");

    if !card.folded_meta.is_empty() {
        let _ = writeln!(
            out,
            "{indent}<p class=\"game-meta\">{}</p>",
            escape_html(&card.folded_meta)
        );
    }
    if !card.mechanism_tags.is_empty() {
        // 折叠态最多 3 个徽章，其余折成 `+N`：徽章墙会压掉标题与观察
        const MAX_FOLDED_TAGS: usize = 3;
        let _ = write!(out, "{indent}<div class=\"game-tags\">");
        for tag in card.mechanism_tags.iter().take(MAX_FOLDED_TAGS) {
            let _ = write!(out, "<span class=\"game-tag\">{}</span>", escape_html(tag));
        }
        let rest = card.mechanism_tags.len().saturating_sub(MAX_FOLDED_TAGS);
        if rest > 0 {
            let _ = write!(out, "<span class=\"game-tag game-tag-more\">+{rest}</span>");
        }
        let _ = writeln!(out, "</div>");
    }
    // 折叠态只显示去标记的纯文本（2 行截断），Markdown 与图片留给展开态
    let observation_plain = markdown::to_plain(&card.observation);
    if !observation_plain.is_empty() {
        let _ = writeln!(
            out,
            "{indent}<p class=\"game-observation\">{}</p>",
            escape_html(&observation_plain)
        );
    }
}

/// 渲染游戏评价页：搜索框 + 左侧 facet 筛选（默认全选）+ 右侧卡片列表。
pub fn games_page(facets: &[GameFacet], cards: &[GameCard]) -> String {
    let total = cards.len();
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
    body.push_str("                <span class=\"games-filter-label\">筛选</span>\n");
    for facet in facets {
        body.push_str("                <div class=\"games-facet\">\n");
        let _ = writeln!(
            body,
            "                    <span class=\"games-facet-title\">{}</span>",
            escape_html(facet.title)
        );
        body.push_str("                    <div class=\"games-facet-options\">\n");
        for value in &facet.values {
            body.push_str("                        <label class=\"games-chip\">\n");
            let _ = writeln!(
                body,
                "                            <input type=\"checkbox\" data-facet=\"{}\" data-value=\"{}\" checked>",
                escape_html(facet.key),
                escape_html(value)
            );
            let _ = writeln!(
                body,
                "                            <span class=\"games-chip-name\">{}</span>",
                escape_html(value)
            );
            body.push_str("                        </label>\n");
        }
        body.push_str("                    </div>\n");
        body.push_str("                </div>\n");
    }
    body.push_str("            </aside>\n");
    body.push_str("            <section class=\"games-results\">\n");
    body.push_str("                <p class=\"games-empty\" hidden>没有找到匹配的游戏。</p>\n");
    body.push_str("                <ul class=\"games-list\">\n");
    for card in cards {
        for line in game_card(card).lines() {
            let _ = writeln!(body, "                    {line}");
        }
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

/// 折叠态封面缩略图（有 `cover` 才渲染）。
fn push_card_cover_thumb(out: &mut String, card: &GameCard, indent: &str) {
    if card.cover_url.is_empty() {
        return;
    }
    let _ = writeln!(
        out,
        "{indent}<img class=\"game-cover\" src=\"{}\" alt=\"\" loading=\"lazy\">",
        escape_html(&card.cover_url)
    );
}

/// 事实行（`<dl class="game-facts">`，含弱化的评分项）：卡片展开态与拆解页共用。
fn push_facts(out: &mut String, card: &GameCard, indent: &str) {
    let has_facts = card.score.is_some() || card.facts.iter().any(|(_, value)| !value.is_empty());
    if !has_facts {
        return;
    }
    let _ = writeln!(out, "{indent}<dl class=\"game-facts\">");
    for (label, value) in &card.facts {
        if value.is_empty() {
            continue;
        }
        let _ = writeln!(
            out,
            "{indent}  <div class=\"game-fact\"><dt>{}</dt><dd>{}</dd></div>",
            escape_html(label),
            escape_html(value)
        );
    }
    if let Some(score) = card.score {
        // 评分只作弱化参考：单独一个 class，样式上不抢眼
        let _ = writeln!(
            out,
            "{indent}  <div class=\"game-fact game-fact-score\"><dt>评分</dt><dd>{score}</dd></div>"
        );
    }
    let _ = writeln!(out, "{indent}</dl>");
}

/// 证据链接行（本地文件落 `/games/<id>/`，`http` 外链新开页）：卡片展开态与拆解页共用。
fn push_evidence(out: &mut String, card: &GameCard, indent: &str) {
    if card.evidence_links.is_empty() {
        return;
    }
    let _ = write!(
        out,
        "{indent}<p class=\"game-evidence\"><span class=\"game-block-label\">证据</span>"
    );
    for link in &card.evidence_links {
        let (label, href) = split_evidence(link);
        let external = href.starts_with("http://") || href.starts_with("https://");
        // 相对游戏目录的本地文件与封面一样落到 `/games/<id>/` 下
        let url = if external {
            href.to_string()
        } else {
            format!("/games/{}/{}", card.id, href.trim_start_matches('/'))
        };
        let attrs = if external {
            " target=\"_blank\" rel=\"noopener noreferrer\""
        } else {
            ""
        };
        let _ = write!(
            out,
            "<a class=\"game-evidence-link\" href=\"{}\"{attrs}>{}</a>",
            escape_html(&url),
            escape_html(label)
        );
    }
    let _ = writeln!(out, "</p>");
}

/// 面试可讲点（每条都是 Markdown）：卡片展开态与拆解页共用。
fn push_interviews(out: &mut String, card: &GameCard, indent: &str) {
    if card.interview_points.is_empty() {
        return;
    }
    let _ = writeln!(
        out,
        "{indent}<div class=\"game-interviews\"><span class=\"game-block-label\">面试可讲点</span><ol>"
    );
    for point in &card.interview_points {
        // 每一条都是 Markdown（可以写长、可以插图）；渲染结果自带 `<p>`，放在 `<li>` 里合法
        let html = markdown::render(point, &card.id);
        let _ = writeln!(out, "{indent}  <li>{}</li>", html.trim());
    }
    let _ = writeln!(out, "{indent}</ol></div>");
}

/// 展开态：事实行 + 观察全文 + 限制 / 诚实边界 / 证据 / 面试点 / 大图。
fn push_card_details(out: &mut String, card: &GameCard, indent: &str) {
    push_facts(out, card, indent);
    push_markdown_block(out, indent, "", "一句话观察", &card.observation, &card.id);
    push_markdown_block(out, indent, "", "限制 / 代价", &card.limitation, &card.id);
    push_markdown_block(
        out,
        indent,
        "game-block-honesty",
        "诚实边界",
        &card.honesty,
        &card.id,
    );
    // 拆解长文（`notes`）不在这里展开：它有自己的拆解页（`breakdown_page`），避免两处重复
    push_evidence(out, card, indent);
    push_interviews(out, card, indent);
    if !card.cover_url.is_empty() {
        let _ = writeln!(
            out,
            "{indent}<img class=\"game-cover-large\" src=\"{}\" alt=\"{}\" loading=\"lazy\">",
            escape_html(&card.cover_url),
            escape_html(&card.name)
        );
    }
}

/// 渲染一张卡片的**拆解页**（`/games/<id>/index.html`，入口是卡片上的「拆解 →」）。
///
/// 这是「一篇负责详细解释的文章」：标题 + 事实行 + 机制标签 + 一句话观察 + 拆解长文（`notes`，
/// Markdown）+ 限制 / 边界 / 证据 / 面试点 + 封面；右下角是与书本页同一套的浮动按钮
/// （返回游戏列表 / 返回首页）。页面零 JS，返回按钮是普通链接。
pub fn breakdown_page(card: &GameCard) -> String {
    let mut body = String::new();
    body.push_str("<main class=\"breakdown\">\n");

    body.push_str("  <header class=\"breakdown-head\">\n");
    let _ = writeln!(
        body,
        "    <h1 class=\"breakdown-title\">{}</h1>",
        escape_html(&card.name)
    );
    if !card.name_en.is_empty() {
        let _ = writeln!(
            body,
            "    <p class=\"breakdown-name-en\">{}</p>",
            escape_html(&card.name_en)
        );
    }
    let _ = writeln!(
        body,
        "    <p class=\"breakdown-badges\"><span class=\"game-priority games-priority-{}\">{}</span></p>",
        card.priority_class,
        escape_html(&card.priority_label)
    );
    if !card.mechanism_tags.is_empty() {
        let _ = write!(body, "    <div class=\"game-tags\">");
        for tag in &card.mechanism_tags {
            let _ = write!(body, "<span class=\"game-tag\">{}</span>", escape_html(tag));
        }
        let _ = writeln!(body, "</div>");
    }
    body.push_str("  </header>\n");

    push_facts(&mut body, card, "  ");
    push_markdown_block(
        &mut body,
        "  ",
        "",
        "一句话观察",
        &card.observation,
        &card.id,
    );

    // 拆解正文（= notes）：直接作为文章主体，不再套「标签 + 块」
    let notes_html = markdown::render(&card.notes, &card.id);
    if !notes_html.trim().is_empty() {
        body.push_str("  <article class=\"breakdown-body game-prose\">\n");
        for line in notes_html.trim().lines() {
            let _ = writeln!(body, "    {line}");
        }
        body.push_str("  </article>\n");
    }

    push_markdown_block(
        &mut body,
        "  ",
        "",
        "限制 / 代价",
        &card.limitation,
        &card.id,
    );
    push_markdown_block(
        &mut body,
        "  ",
        "game-block-honesty",
        "诚实边界",
        &card.honesty,
        &card.id,
    );
    push_evidence(&mut body, card, "  ");
    push_interviews(&mut body, card, "  ");
    if !card.cover_url.is_empty() {
        let _ = writeln!(
            body,
            "  <img class=\"game-cover-large\" src=\"{}\" alt=\"{}\" loading=\"lazy\">",
            escape_html(&card.cover_url),
            escape_html(&card.name)
        );
    }

    // 右下角浮动按钮：与书本页同一套（返回游戏列表 / 返回首页）
    body.push_str("  ");
    body.push_str(&floating_nav_snippet(&[
        ("/games/", "← 返回游戏列表"),
        ("/", "← 返回首页"),
    ]));
    body.push('\n');
    body.push_str("</main>");

    page_shell(
        &format!("拆解：{} - 个人自用网站", card.name),
        &["/assets/games.css", "/assets/breakdown.css"],
        None,
        &body,
    )
}

/// 渲染一块 Markdown 长文本（空内容 / 渲染后为空则整块不输出）。
///
/// 容器用 `<div>` 而不是 `<p>`：Markdown 会产出 `<p>` / `<ul>` / `<table>`，塞进 `<p>` 是
/// 非法嵌套（浏览器会强行闭合，后面的结构就乱了）。
fn push_markdown_block(
    out: &mut String,
    indent: &str,
    extra_class: &str,
    label: &str,
    markdown_text: &str,
    game_id: &str,
) {
    let html = markdown::render(markdown_text, game_id);
    if html.trim().is_empty() {
        return;
    }
    let class = if extra_class.is_empty() {
        "game-block".to_string()
    } else {
        format!("game-block {extra_class}")
    };
    let _ = writeln!(out, "{indent}<div class=\"{class}\">");
    let _ = writeln!(
        out,
        "{indent}  <span class=\"game-block-label\">{}</span>",
        escape_html(label)
    );
    let _ = writeln!(out, "{indent}  <div class=\"game-prose\">");
    for line in html.trim().lines() {
        let _ = writeln!(out, "{indent}    {line}");
    }
    let _ = writeln!(out, "{indent}  </div>");
    let _ = writeln!(out, "{indent}</div>");
}

/// 拆分证据链接：`标签|地址` 或纯地址；两侧空白会去掉。
fn split_evidence(link: &str) -> (&str, &str) {
    match link.split_once('|') {
        Some((label, href)) => (label.trim(), href.trim()),
        None => (link.trim(), link.trim()),
    }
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
