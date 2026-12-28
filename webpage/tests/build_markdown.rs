//! `build/markdown.rs`（卡片长文本的 Markdown 渲染）的集成测试。
//!
//! 重点覆盖：常见写作标记能渲染、**不输出原始 HTML**、链接 / 图片白名单、本地图片路径
//! 改写成 `/games/<id>/<文件名>`，以及折叠态用的纯文本转换。

#[path = "../build/markdown.rs"]
mod markdown;

/// 常见写作标记（粗体、列表、引用、代码）都渲染成对应标签。
#[test]
fn test_markdown_should_render_basic_blocks() {
    let html = markdown::render("**重点**\n\n- 第一条\n- 第二条\n\n> 引用", "stellaris");

    assert!(html.contains("<strong>重点</strong>"), "{html}");
    assert!(html.contains("<ul>"), "{html}");
    assert!(html.contains("<li>第一条</li>"), "{html}");
    assert!(html.contains("<blockquote>"), "{html}");
}

/// 软换行按中文写作习惯渲染成 `<br>`（回车就是换行，等价 GFM breaks）。
#[test]
fn test_markdown_should_turn_soft_break_into_br() {
    let html = markdown::render("第一行\n第二行", "g");
    assert!(html.contains("第一行<br />"), "应把软换行变成 <br>：{html}");
}

/// 本地图片改写成站点根绝对路径 `/games/<id>/<文件名>`（带 `./` 前缀同样处理）。
#[test]
fn test_markdown_should_rewrite_local_image_to_game_asset_url() {
    let html = markdown::render("![危机时间线](crisis.png)", "stellaris");
    assert!(
        html.contains(r#"src="/games/stellaris/crisis.png""#),
        "{html}"
    );
    assert!(html.contains(r#"alt="危机时间线""#), "{html}");

    let dotted = markdown::render("![](./crisis.png)", "stellaris");
    assert!(
        dotted.contains(r#"src="/games/stellaris/crisis.png""#),
        "{dotted}"
    );
}

/// 外链图片原样保留（不套 `/games/<id>/` 前缀）。
#[test]
fn test_markdown_should_keep_remote_image() {
    let html = markdown::render("![图](https://example.com/a.png)", "stellaris");
    assert!(
        html.contains(r#"src="https://example.com/a.png""#),
        "{html}"
    );
}

/// 路径穿越 / 带目录 / 带 scheme 的图片目标一律丢弃（既不做死图，也不越权读文件）。
#[test]
fn test_markdown_should_drop_unsafe_image_targets() {
    for target in [
        "../secret.png",
        "img/a.png",
        "javascript:alert(1).png",
        "C:\\a.png",
    ] {
        let html = markdown::render(&format!("![图]({target})"), "g");
        assert!(
            !html.contains("<img"),
            "非法图片目标应被丢弃：{target} → {html}"
        );
    }
}

/// 原始 HTML 一律不输出：脚本块整个丢掉，行内标签被丢、文字保留。
#[test]
fn test_markdown_should_drop_raw_html() {
    let html = markdown::render("<script>alert(1)</script>\n\n正文 ok\n\n<b>加粗</b>", "g");
    assert!(!html.contains("<script"), "{html}");
    assert!(!html.contains("alert(1)"), "脚本块应整段丢弃：{html}");
    assert!(!html.contains("<b>"), "行内 HTML 标签应被丢弃：{html}");
    assert!(html.contains("正文 ok"), "{html}");
    assert!(html.contains("加粗"), "行内标签的文字要保留：{html}");
}

/// 链接白名单：`http(s)` 与本地文件名保留；`javascript:` 降级成纯文字（文字不丢、没有 `<a>`）。
#[test]
fn test_markdown_should_filter_link_targets() {
    let remote = markdown::render("[文档](https://example.com/x)", "g");
    assert!(
        remote.contains(r#"href="https://example.com/x""#),
        "{remote}"
    );

    let local = markdown::render("[截图](shot.png)", "g");
    assert!(local.contains(r#"href="/games/g/shot.png""#), "{local}");

    let bad = markdown::render("[点我](javascript:alert(1))", "g");
    assert!(!bad.contains("<a"), "危险链接应被降级：{bad}");
    assert!(bad.contains("点我"), "链接文字要保留：{bad}");
}

/// 表格（`ENABLE_TABLES`）能渲染——长篇拆解里放对照表很常用。
#[test]
fn test_markdown_should_render_tables() {
    let html = markdown::render("| 列 | 值 |\n|---|---|\n| A | 1 |", "g");
    assert!(html.contains("<table>"), "{html}");
    assert!(html.contains("<td>A</td>"), "{html}");
}

/// 空文本渲染成空串（调用方据此整块不输出）。
#[test]
fn test_markdown_should_render_empty_text_as_empty() {
    assert_eq!(markdown::render("", "g"), "");
    assert_eq!(markdown::render("   \n\n", "g").trim(), "");
}

/// `to_plain`：去标记、去图片（不留 alt）、链接留文字，并压成一行。
#[test]
fn test_markdown_to_plain_should_strip_markup() {
    let plain = markdown::to_plain("## 标题\n\n**重点** 与 [链接](https://x.y)\n\n![图](a.png)");

    assert!(plain.contains("标题"), "{plain}");
    assert!(plain.contains("重点"), "{plain}");
    assert!(plain.contains("链接"), "{plain}");
    assert!(!plain.contains('*'), "{plain}");
    assert!(!plain.contains('#'), "{plain}");
    assert!(!plain.contains("!["), "{plain}");
    assert!(!plain.contains("图"), "图片整体丢弃，不留 alt：{plain}");
    assert!(
        !plain.contains('\n'),
        "折叠态只有 2 行，必须压成一行：{plain}"
    );
}

/// `local_image_targets`：只列本地图片名（去重），外链与非法目标不算。
#[test]
fn test_markdown_local_image_targets_should_list_local_only() {
    let text = concat!(
        "![a](one.png)\n\n",
        "![b](./one.png)\n\n",
        "![c](two.jpg)\n\n",
        "![d](https://example.com/x.png)\n\n",
        "![e](../bad.png)"
    );
    assert_eq!(
        markdown::local_image_targets(text),
        vec!["one.png", "two.jpg"]
    );
}
