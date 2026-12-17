//! `build/util.rs` 中纯函数的集成测试。
//!
//! 构建脚本中的逻辑无法被 `cargo test` 直接执行，这里通过 `#[path]` 复用同一份源码，
//! 让标识生成、HTML 注入、脚本后处理与各页面模板也获得测试覆盖。

#[path = "../build/util.rs"]
mod util;

/// 验证 ASCII 别名生成：常规名称、含非 ASCII 字符的名称、以及连续分隔符折叠。
#[test]
fn test_ascii_id_should_slugify_ascii_and_strip_non_ascii() {
    assert_eq!(util::ascii_id("Algorithm"), "algorithm");
    assert_eq!(util::ascii_id("My-Book Name.md"), "my-book-name");
    // 中文等非 ASCII 字符应被丢弃，两侧 ASCII 片段以单个 `-` 连接
    assert_eq!(
        util::ascii_id("WSL2_Ubuntu安装CUDA、torch.md"),
        "wsl2-ubuntu-cuda-torch"
    );
}

/// 验证连续非法字符只折叠成一个分隔符，避免出现 `a--b` 这类不稳定别名。
#[test]
fn test_ascii_id_should_collapse_repeated_separators() {
    assert_eq!(util::ascii_id("a--b.md"), "a-b");
    assert_eq!(util::ascii_id("---hello---"), "hello");
}

/// 验证纯非 ASCII 名称会回退为稳定的、彼此不同的 `book-<hash>` 别名。
#[test]
fn test_ascii_id_should_fallback_for_non_ascii_names() {
    let first = util::ascii_id("算法.md");
    let second = util::ascii_id("算法.md");
    let other = util::ascii_id("数据结构.md");

    assert!(first.starts_with("book-"), "别名应以 book- 开头：{first}");
    assert_eq!(first.len(), "book-".len() + 16, "应带 16 位十六进制哈希");
    assert_eq!(first, second, "同一输入必须稳定");
    assert_ne!(first, other, "不同名称必须产生不同别名，否则会互相覆盖");
}

/// 验证 HTML 转义覆盖全部特殊字符，确保用户内容不会破坏页面结构。
#[test]
fn test_escape_html_should_escape_special_characters() {
    assert_eq!(
        util::escape_html(r#"<a href="x">&'</a>"#),
        "&lt;a href=&quot;x&quot;&gt;&amp;&#39;&lt;/a&gt;"
    );
    assert_eq!(util::escape_html("算法笔记"), "算法笔记");
}

/// 站点图标 `<link>` 覆盖 4 个图标文件，且都指向 `/assets/`。
#[test]
fn test_favicon_links_should_point_to_assets() {
    let links = util::favicon_links();
    for name in [
        "favicon.ico",
        "favicon-32.png",
        "apple-touch-icon-180.png",
        "icon-192.png",
    ] {
        assert!(
            links.contains(&format!("/assets/{name}")),
            "缺少图标引用：{name}"
        );
    }
}

/// 导航按钮组固定在右下角（避开书籍正文/侧边栏），且同时含两个入口。
#[test]
fn test_nav_buttons_should_be_positioned_bottom_right() {
    let snippet = util::nav_buttons_snippet("/", "/knowledge/");

    assert!(snippet.contains("position:fixed"), "应为浮动定位");
    assert!(snippet.contains("right:16px"), "应贴右边");
    assert!(snippet.contains("bottom:16px"), "应贴底部");
    assert!(snippet.contains("返回主页"), "应包含返回主页入口");
    assert!(snippet.contains("返回知识库"), "应包含返回知识库入口");
    assert!(
        snippet.contains(r#"href="/knowledge/""#),
        "知识库入口应指向 /knowledge/"
    );
    assert!(snippet.contains(r#"href="/""#), "主页入口应指向 /");
}

/// 按钮组优先**紧跟 `<body>` 开标签**插入：这样不会被 body 末尾的同步脚本拖到最后。
#[test]
fn test_inject_nav_buttons_should_insert_right_after_body_open() {
    let html = "<html><body><h1>hi</h1></body></html>";
    let injected = util::inject_nav_buttons(html, "/", "/knowledge/");

    let body_open = injected.find("<body>").expect("应保留 <body>") + "<body>".len();
    assert!(
        injected[body_open..].starts_with("<div style="),
        "按钮组应紧跟在 <body> 之后：{}",
        &injected[body_open..body_open + 40]
    );
    let button = injected.find("返回主页").expect("应包含返回按钮");
    let end_body = injected.find("</body>").unwrap();
    assert!(button < end_body, "按钮仍应位于 </body> 之前");

    // 带属性的 <body> 与大小写混写同样能定位
    let with_attr = util::inject_nav_buttons(
        r#"<html><BODY class="book"><p>x</p></BODY></html>"#,
        "/",
        "/knowledge/",
    );
    let after_body =
        with_attr.find(r#"<BODY class="book">"#).unwrap() + r#"<BODY class="book">"#.len();
    assert!(
        with_attr[after_body..].starts_with("<div style="),
        "带属性 / 大写的 <body> 也应被识别"
    );
}

/// 找不到 `<body>` 时退回插到 `</body>` 之前；两者都没有则追加到末尾。
#[test]
fn test_inject_nav_buttons_should_fallback_when_body_missing() {
    let before_end = util::inject_nav_buttons("<p>x</p></body>", "/", "/knowledge/");
    assert!(before_end.find("返回主页").unwrap() < before_end.find("</body>").unwrap());

    let appended = util::inject_nav_buttons("<div>片段</div>", "/", "/knowledge/");
    assert!(appended.starts_with("<div>片段</div>"));
    assert!(appended.contains("返回主页"));
}

/// `defer_scripts` 给同步外链 `<script src>` 加 `defer`，并跳过已延迟 / 行内脚本。
#[test]
fn test_defer_scripts_should_add_defer_only_to_sync_external_scripts() {
    let html = concat!(
        "<script src=\"a.js\"></script>",
        "<script src=\"b.js\" defer></script>",
        "<script async src=\"c.js\"></script>",
        "<script type=\"module\" src=\"d.js\"></script>",
        "<script>var x = 1;</script>",
    );
    let out = util::defer_scripts(html);

    assert!(out.contains(r#"<script src="a.js" defer></script>"#));
    assert!(out.contains(r#"<script src="b.js" defer></script>"#));
    assert!(out.contains(r#"<script async src="c.js"></script>"#));
    assert!(out.contains(r#"<script type="module" src="d.js"></script>"#));
    assert!(out.contains("<script>var x = 1;</script>"));
}

/// `strip_script_tags_containing` 整段删除命中的脚本标签（含配对 `</script>`）。
#[test]
fn test_strip_script_tags_containing_should_remove_matching_script_pair() {
    let html = concat!(
        "<head><script src=\"toc.js\"></script></head>",
        "<body><script src=\"mermaid-abc.min.js\"></script>",
        "<script src=\"mermaid-init.js\"></script>",
        "<script src=\"book.js\"></script></body>",
    );
    let out = util::strip_script_tags_containing(html, "mermaid");

    assert!(!out.contains("mermaid"), "mermaid 脚本应被全部移除：{out}");
    assert!(
        out.contains(r#"<script src="toc.js"></script>"#),
        "其它脚本应保留"
    );
    assert!(
        out.contains(r#"<script src="book.js"></script>"#),
        "其它脚本应保留"
    );
}

/// 文章页模板：转义标题、嵌入正文、注入按钮，且正文无 h1 时补一个。
#[test]
fn test_article_page_should_render_title_body_and_button() {
    let page = util::article_page("<标题>", "<p>正文</p>", "/", "/knowledge/");

    assert!(page.contains("<title>&lt;标题&gt;</title>"), "标题需转义");
    assert!(
        page.contains("<h1>&lt;标题&gt;</h1>"),
        "无一级标题时应由模板补上"
    );
    assert!(page.contains("<p>正文</p>"), "正文需原样嵌入");
    assert!(page.contains("返回主页"), "应注入返回主页按钮");
    assert!(page.contains("返回知识库"), "应注入返回知识库按钮");
    assert!(page.contains("</body>"), "应生成完整 HTML");
    // 按钮紧跟 <body>，位于正文之前
    let button = page.find("返回主页").unwrap();
    let body_open = page.find("<body>").unwrap();
    let article = page.find("<article").unwrap();
    assert!(body_open < button && button < article);
}

/// 正文自带一级标题时不再重复渲染模板标题。
#[test]
fn test_article_page_should_not_duplicate_existing_h1() {
    let page = util::article_page("标题", "<h1>正文标题</h1>", "/", "/knowledge/");

    assert_eq!(page.matches("<h1>").count(), 1, "只应保留正文自带的标题");
    assert!(page.contains("<title>标题</title>"));
}

/// 主页：三个入口指向路径式 URL，引用 base.css / home.css，不引 site.js（零 JS）。
#[test]
fn test_home_page_should_link_to_three_sections_without_js() {
    let page = util::home_page();

    assert!(page.starts_with("<!DOCTYPE html>"));
    assert!(page.contains(r#"<a class="home-button" href="/knowledge/">知识库</a>"#));
    assert!(page.contains(r#"<a class="home-button" href="/games/">游戏评价</a>"#));
    assert!(page.contains(r#"<a class="home-button" href="/projects/">项目</a>"#));
    assert!(page.contains(r#"href="/assets/base.css""#));
    assert!(page.contains(r#"href="/assets/home.css""#));
    assert!(!page.contains("site.js"), "主页不应加载脚本");
    assert!(page.contains("个人自用网站"));
}

/// 知识库页：卡片带小写 data-name 与链接，空态初始隐藏，加载 site.js。
#[test]
fn test_knowledge_page_should_render_cards_with_search_data() {
    let cards = [util::BookCard {
        name: "Rust 实战",
        intro: "一本关于 Rust 的书",
        url: "/books/rust.html",
        icon: "📄",
    }];
    let page = util::knowledge_page(&cards);

    assert!(page.contains(r#"<a class="book-card" href="/books/rust.html" data-name="rust 实战">"#));
    assert!(page.contains("<div class=\"book-card-title\">Rust 实战</div>"));
    assert!(page.contains("<div class=\"book-card-intro\">一本关于 Rust 的书</div>"));
    assert!(page.contains(r#"<p class="kb-empty" hidden>"#));
    assert!(page.contains(r#"<script type="module" src="/assets/site.js"></script>"#));
    assert!(page.contains("<title>知识库 - 个人自用网站</title>"));
}

/// 项目页：地址为空渲染灰色占位；非空渲染外链；空简介整行不渲染。
#[test]
fn test_projects_page_should_placeholder_empty_url_and_link_others() {
    let rows = [
        util::ProjectRow {
            name: "Ledger App",
            purpose: "个人记账",
            url: "",
        },
        util::ProjectRow {
            name: "简历管理工具",
            purpose: "",
            url: "https://example.com/cv",
        },
    ];
    let page = util::projects_page(&rows);

    assert!(page.contains(r#"<li class="projects-item" data-name="ledger app">"#));
    assert!(page.contains(r#"<p class="projects-purpose">个人记账</p>"#));
    assert!(page.contains(r#"<span class="projects-url projects-url-empty">地址不公开</span>"#));
    // 第二项简介为空：不渲染 purpose 段落
    assert!(!page.contains(r#"<p class="projects-purpose"></p>"#));
    assert!(page.contains(
        r#"<a class="projects-url" href="https://example.com/cv" target="_blank" rel="noopener noreferrer">https://example.com/cv</a>"#
    ));
    assert!(page.contains(r#"<p class="projects-empty" hidden>"#));
}

/// 游戏页：标签复选框默认全选、条目带 search data、meta/score 按需渲染、计数与空态。
#[test]
fn test_games_page_should_render_filters_rows_and_counts() {
    let tags = [
        util::GameTagView {
            name: "Rhythm Games",
            zh: "音乐节奏游戏",
            desc: "说明",
        },
        util::GameTagView {
            name: "Sports Games",
            zh: "体育游戏",
            desc: "说明2",
        },
    ];
    let owned_tags: Vec<String> = vec!["Rhythm Games".to_string(), "Sports Games".to_string()];
    let rows = [
        util::GameRow {
            name: "Celeste",
            score: Some(9.0),
            meta: Some("PC · 已通关"),
            tags: &owned_tags,
            review: "很好玩",
        },
        util::GameRow {
            name: "无分游戏",
            score: None,
            meta: None,
            tags: &[],
            review: "",
        },
    ];
    let page = util::games_page(&tags, &rows);

    // 标签复选框：默认全选、带 data-tag；「?」浮层初始隐藏
    assert!(page.contains(r#"<input type="checkbox" data-tag="Rhythm Games" checked>"#));
    assert!(page.contains(r#"<input type="checkbox" data-tag="Sports Games" checked>"#));
    assert!(page.contains(r#"<div class="games-tag-tip" hidden>"#));
    assert!(page.contains(r#"<span class="games-tag-name">音乐节奏游戏</span>"#));

    // 条目：小写 data-name、`|` 分隔的 data-tags
    assert!(page.contains(r#"data-name="celeste" data-tags="Rhythm Games|Sports Games""#));
    assert!(page.contains(r#"<span class="games-score">9</span>"#));
    assert!(page.contains(r#"<p class="games-meta">PC · 已通关</p>"#));
    assert!(page.contains(r#"<span class="games-badge">Rhythm Games</span>"#));

    // 第二项 score / meta 为 None、tags 为空 → 相应片段都不渲染；全页只出现 1 个 score
    assert!(page.contains(r#"data-name="无分游戏" data-tags="""#));
    assert_eq!(
        page.matches(r#"<span class="games-score">"#).count(),
        1,
        "只有第一条游戏带分数"
    );
    assert_eq!(
        page.matches(r#"<p class="games-meta">"#).count(),
        1,
        "只有第一条游戏带 meta 行"
    );
    assert_eq!(
        page.matches(r#"<div class="games-badges">"#).count(),
        1,
        "标签为空的游戏不渲染徽章区"
    );

    // 计数初始 = 全部数量；空态隐藏
    assert!(page.contains(r#"title="当前筛选出 2 个，共 2 个""#));
    assert!(page.contains(r#"<span class="games-count-shown">2</span>"#));
    assert!(page.contains(r#"<span class="games-count-total">2</span>"#));
    assert!(page.contains(r#"<p class="games-empty" hidden>"#));
}

/// 404 页：提示 404、返回主页链接，并用内联脚本把访问路径写入 .nf-path。
#[test]
fn test_not_found_page_should_show_404_and_back_home() {
    let page = util::not_found_page();

    assert!(page.contains(r#"<p class="nf-code">404</p>"#));
    assert!(page.contains(r#"<a class="nf-home" href="/">返回主页</a>"#));
    assert!(page.contains("location.pathname"));
    assert!(page.contains(r#"href="/assets/not_found.css""#));
}
