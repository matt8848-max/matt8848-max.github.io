//! 卡片长文本的 Markdown 渲染（站点卡片模板与本地编辑器预览共用）。
//!
//! 只支持写作用得到的子集：标题、段落、粗体 / 斜体 / 删除线、行内代码、代码块、列表、引用、
//! 表格、链接、图片。三条安全约束：
//!
//! + **不输出原始 HTML**：`Event::Html` / `Event::InlineHtml` 直接丢弃（正文里只允许我们自己
//!   渲染出来的 HTML，杜绝 `<script>` 这类注入）；
//! + 链接 / 图片只放行 `http(s)://`、`mailto:` 与**本地单层文件名**，其它（`javascript:`、
//!   `../`、带目录的路径）一律降级：链接只留文字、图片丢弃；
//! + 本地文件改写为 `/games/<id>/<文件名>`，与封面 / 证据图走同一条路径规则。
//!
//! 只依赖 `pulldown-cmark` 与标准库，不触碰文件系统。

use pulldown_cmark::{html, CowStr, Event, Options, Parser, Tag, TagEnd};

/// 解析选项：表格与删除线够写作用，其余（脚注、任务列表等）不开，省得 CSS 也要跟着长。
fn options() -> Options {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options
}

/// 渲染 Markdown 成 HTML 片段。
///
/// `game_id` 用于把本地图片 / 本地链接改写成 `/games/<id>/<文件名>`。
pub fn render(text: &str, game_id: &str) -> String {
    let events = rewrite(text, game_id);
    let mut out = String::with_capacity(text.len() * 2);
    html::push_html(&mut out, events.into_iter());
    out
}

/// 去掉 Markdown 标记后的纯文本（折叠态 2 行截断、悬停 `title` 文案用）。
///
/// 图片整体丢弃（不留 alt——2 行预览里 alt 是噪音），链接只留文字，各类换行折成空格。
pub fn to_plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut skipping_image = 0usize;
    for event in Parser::new_ext(text, options()) {
        if skipping_image > 0 {
            match event {
                Event::Start(Tag::Image { .. }) => skipping_image += 1,
                Event::End(TagEnd::Image) => skipping_image -= 1,
                _ => {}
            }
            continue;
        }
        match event {
            Event::Start(Tag::Image { .. }) => skipping_image = 1,
            Event::Text(chunk) | Event::Code(chunk) => out.push_str(&chunk),
            Event::SoftBreak | Event::HardBreak | Event::Rule => out.push(' '),
            // 块级边界折成空格，最后统一压空白
            Event::End(
                TagEnd::Paragraph
                | TagEnd::Heading(_)
                | TagEnd::Item
                | TagEnd::CodeBlock
                | TagEnd::TableCell,
            ) => out.push(' '),
            _ => {}
        }
    }
    // Markdown 里的换行 / 缩进不该影响折叠态的 2 行展示
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 抽出正文里引用的**本地**图片文件名（`http(s)` 外链不算），给「缺图」告警用。
///
/// 与 [`render`] 用同一套本地路径规则：`render` 会丢弃的非法目标，这里也不当成引用。
pub fn local_image_targets(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for event in Parser::new_ext(text, options()) {
        let Event::Start(Tag::Image { dest_url, .. }) = event else {
            continue;
        };
        if is_remote(&dest_url) {
            continue;
        }
        let Some(name) = local_name(&dest_url) else {
            continue;
        };
        if !names.iter().any(|existing| existing == name) {
            names.push(name.to_string());
        }
    }
    names
}

/// 把解析出的 Markdown 事件流改写成「只含白名单内容」的事件流。
///
/// 返回 `Event<'a>`（与输入同生命周期）：只有被改写的 URL 需要转成自有字符串
/// （`CowStr::Boxed` 不借用输入，能当任意生命周期用）。
fn rewrite<'a>(text: &'a str, game_id: &'a str) -> Vec<Event<'a>> {
    let mut out: Vec<Event<'a>> = Vec::new();
    // 非法图片要连里面的 alt 文字一起吞掉（靠深度计数，图片不能嵌套但这样更稳）
    let mut skipping_image = 0usize;
    // 每个链接是否放行：非法链接只丢「标签」，里面的文字与强调照常输出
    let mut link_allowed: Vec<bool> = Vec::new();

    for event in Parser::new_ext(text, options()) {
        if skipping_image > 0 {
            match &event {
                Event::Start(Tag::Image { .. }) => skipping_image += 1,
                Event::End(TagEnd::Image) => skipping_image -= 1,
                _ => {}
            }
            continue;
        }
        match event {
            // 原始 HTML 一律丢弃
            Event::Html(_) | Event::InlineHtml(_) => {}
            // 中文写作习惯：回车就是换行（等价 GFM breaks）
            Event::SoftBreak => out.push(Event::HardBreak),
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                title,
                id,
            }) => match resolve_url(&dest_url, game_id) {
                Some(url) => {
                    out.push(Event::Start(Tag::Link {
                        link_type,
                        dest_url: CowStr::from(url),
                        title,
                        id,
                    }));
                    link_allowed.push(true);
                }
                // 非法链接：不输出 `<a>`，但内部文字照常保留
                None => link_allowed.push(false),
            },
            Event::End(TagEnd::Link) => {
                if link_allowed.pop().unwrap_or(false) {
                    out.push(Event::End(TagEnd::Link));
                }
            }
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                title,
                id,
            }) => match resolve_url(&dest_url, game_id) {
                Some(url) => out.push(Event::Start(Tag::Image {
                    link_type,
                    dest_url: CowStr::from(url),
                    title,
                    id,
                })),
                // 非法图片：整个丢掉（连 alt 也不要）
                None => skipping_image = 1,
            },
            other => out.push(other),
        }
    }
    out
}

/// 处理链接 / 图片的目标地址：外链原样保留，本地单层文件名落成 `/games/<id>/<文件名>`，
/// 其余返回 `None`（调用方降级处理）。
fn resolve_url(target: &str, game_id: &str) -> Option<String> {
    let trimmed = target.trim();
    if is_remote(trimmed) {
        return Some(trimmed.to_string());
    }
    local_name(trimmed).map(|name| format!("/games/{game_id}/{name}"))
}

/// 是否放行的手写外链（`mailto:` 只对链接有意义，图片不会用它，但共用一套判断更省心）。
fn is_remote(target: &str) -> bool {
    let lower = target.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")
}

/// 本地目标 → 单层文件名；含目录分隔符、`..`、scheme（`:`）或为空都算非法。
fn local_name(target: &str) -> Option<&str> {
    let trimmed = target.trim();
    let name = trimmed.strip_prefix("./").unwrap_or(trimmed);
    let is_safe = !name.is_empty()
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains("..")
        && !name.contains(':');
    if is_safe {
        Some(name)
    } else {
        None
    }
}
