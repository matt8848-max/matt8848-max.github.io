//! `build/util.rs` 中纯函数的集成测试。
//!
//! 构建脚本中的逻辑无法被 `cargo test` 直接执行，这里通过 `#[path]` 复用同一份源码，
//! 让标识生成、HTML 注入、脚本后处理与各页面模板也获得测试覆盖。

// `util.rs` 的 `GameCard::from_entry` / `game_facets` 需要 `crate::data`，测试与构建脚本一样在
// crate 根声明 data。这里只用到其中一部分（GameEntry 与几个枚举），其余项由构建脚本 /
// 编辑器使用，故对本测试的「未使用」告警放行。
#[path = "../build/data.rs"]
#[allow(dead_code)]
mod data;
// 卡片模板里的长文本走 Markdown 渲染（`crate::markdown`）；`local_image_targets` 只有构建脚本
// 与编辑器（缺图告警）用到，本测试里用不到，同样放行。
#[path = "../build/markdown.rs"]
#[allow(dead_code)]
mod markdown;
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

/// 文章页内联样式必须约束配图宽度，否则长图会把窄屏正文撑破。
#[test]
fn test_article_page_should_constrain_images_in_css() {
    let page = util::article_page("标题", "<p>x</p>", "/", "/knowledge/");

    assert!(page.contains(".dx-article img{"), "应给文章配图加样式规则");
    assert!(page.contains("max-width:100%"), "配图宽度不应超过正文栏宽");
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

/// 构造一张字段齐全的测试卡片（覆盖折叠态与展开态的所有分支）。
fn sample_card() -> util::GameCard {
    util::GameCard {
        id: "stellaris".to_string(),
        name: "群星".to_string(),
        name_en: "Stellaris".to_string(),
        priority_label: "主拆解".to_string(),
        priority_class: "main",
        cover_url: "/games/stellaris/cover.jpg".to_string(),
        folded_meta: "系统/数值/技术策划 · 进行中 · 500h+ · 主线通关".to_string(),
        mechanism_tags: vec![
            "复杂系统耦合".to_string(),
            "资源循环".to_string(),
            "长线养成".to_string(),
            "随机性".to_string(),
        ],
        observation: "经济与危机互相牵制。".to_string(),
        facts: vec![
            ("平台".to_string(), "PC".to_string()),
            ("年份".to_string(), "2016".to_string()),
            // 空值项必须整项跳过
            ("难度".to_string(), String::new()),
        ],
        score: Some(10.0),
        limitation: "后期操作密度高".to_string(),
        honesty: "仅玩 mod 未制作".to_string(),
        evidence_links: vec![
            "成就截图|img/ach.png".to_string(),
            "拆解文档|https://example.com/x".to_string(),
        ],
        breakdown_url: "/games/stellaris/index.html".to_string(),
        interview_points: vec![
            "系统耦合".to_string(),
            "数值膨胀".to_string(),
            "事件节奏".to_string(),
        ],
        data: vec![
            ("name".to_string(), "群星 stellaris".to_string()),
            (
                "mechanism".to_string(),
                "复杂系统耦合|资源循环|长线养成|随机性".to_string(),
            ),
            ("priority".to_string(), "主拆解".to_string()),
        ],
        ..Default::default()
    }
}

/// 折叠态（`<summary>`）：锚点与 data-*、标题 / 徽章 / meta / 观察、最多 3 个机制徽章、拆解按钮。
#[test]
fn test_game_card_should_render_folded_state() {
    let html = util::game_card(&sample_card());

    assert!(
        html.starts_with(r#"<li class="games-item" id="game-stellaris""#),
        "应带锚点 id：{}",
        &html[..60.min(html.len())]
    );
    assert!(html.contains(r#"data-name="群星 stellaris""#));
    assert!(html.contains(r#"data-mechanism="复杂系统耦合|资源循环|长线养成|随机性""#));
    assert!(html.contains(r#"data-priority="主拆解""#));

    assert!(html.contains(r#"<details class="game-card">"#));
    assert!(html.contains(r#"<summary class="game-summary">"#));
    assert!(html.contains(r#"<img class="game-cover" src="/games/stellaris/cover.jpg""#));
    assert!(html.contains(r#"<span class="game-name">群星</span>"#));
    assert!(html.contains(r#"<span class="game-name-en">Stellaris</span>"#));
    assert!(html.contains(r#"<span class="game-priority games-priority-main">主拆解</span>"#));
    assert!(html.contains(r#"<span class="game-honesty-dot" title="诚实边界：仅玩 mod 未制作""#));
    // 「拆解 →」跳到拆解页（同标签页：链接上不带 target="_blank"）
    assert!(
        html.contains(r#"<a class="game-breakdown" href="/games/stellaris/index.html">拆解 →</a>"#),
        "{html}"
    );
    assert!(
        html.contains(r#"<p class="game-meta">系统/数值/技术策划 · 进行中 · 500h+ · 主线通关</p>"#)
    );
    // 折叠态最多 3 个机制徽章，第 4 个折成 +1
    assert_eq!(
        html.matches(r#"class="game-tag""#).count(),
        3,
        "折叠态只显示前 3 个机制标签"
    );
    assert!(html.contains(r#"<span class="game-tag game-tag-more">+1</span>"#));
    assert!(html.contains(r#"<p class="game-observation">经济与危机互相牵制。</p>"#));
}

/// 展开态（`.game-body`）：事实行（空值跳过）/ 评分弱化 / 限制 / 边界 / 证据 / 面试点 / 大图。
#[test]
fn test_game_card_should_render_expanded_state() {
    let html = util::game_card(&sample_card());

    assert!(html.contains(r#"<div class="game-fact"><dt>平台</dt><dd>PC</dd></div>"#));
    assert!(html.contains(r#"<div class="game-fact"><dt>年份</dt><dd>2016</dd></div>"#));
    assert!(!html.contains("<dt>难度</dt>"), "值为空的事实项应整项跳过");
    // 评分单独一个 class 做弱化，不参与排序
    assert!(
        html.contains(r#"<div class="game-fact game-fact-score"><dt>评分</dt><dd>10</dd></div>"#)
    );
    // 长文本块：标签独占一行 + `.game-prose` 里是 Markdown 渲染结果（容器是 `<div>`，
    // 因为渲染会产出 `<p>` / `<ul>`，塞进 `<p>` 是非法嵌套）
    assert!(html.contains(r#"<div class="game-block">"#));
    assert!(html.contains(r#"<span class="game-block-label">限制 / 代价</span>"#));
    assert!(html.contains(r#"<div class="game-prose">"#));
    assert!(html.contains("<p>后期操作密度高</p>"));
    assert!(html.contains(r#"<div class="game-block game-block-honesty">"#));
    assert!(html.contains(r#"<span class="game-block-label">诚实边界</span>"#));
    assert!(html.contains("<p>仅玩 mod 未制作</p>"));
    // 证据：相对路径落到 /games/<id>/，http 链接新开页
    assert!(html.contains(
        r#"<a class="game-evidence-link" href="/games/stellaris/img/ach.png">成就截图</a>"#
    ));
    assert!(html.contains(
        r#"<a class="game-evidence-link" href="https://example.com/x" target="_blank" rel="noopener noreferrer">拆解文档</a>"#
    ));
    assert!(html.contains("<li><p>系统耦合</p></li>"));
    assert!(html.contains(r#"<img class="game-cover-large" src="/games/stellaris/cover.jpg""#));
}

/// 长文本字段（观察 / 限制 / 边界 / 面试点）走 Markdown：折叠态只显示去标记的纯文本，
/// 展开态渲染标签与本地插图；`notes` 不进卡片（它在拆解页里渲染）。
#[test]
fn test_game_card_should_render_markdown_prose_only_when_expanded() {
    let card = util::GameCard {
        id: "stellaris".to_string(),
        name: "群星".to_string(),
        priority_label: "主拆解".to_string(),
        priority_class: "main",
        observation: "**经济**决定上限\n\n![时间线](crisis.png)".to_string(),
        limitation: "- 后期操作密度高\n- 事件节奏乱".to_string(),
        honesty: "**仅**玩 mod 未制作".to_string(),
        interview_points: vec!["资源循环的**负反馈**".to_string()],
        notes: "## 系统耦合\n\n![证据](ech.png)".to_string(),
        ..Default::default()
    };
    let html = util::game_card(&card);

    // 折叠态就是 `<summary>…</summary>`：观察是去标记的纯文本，图片整个省略，不能漏出 `**` / `![`
    let summary_end = html.find("</summary>").expect("可展开卡片应含 summary");
    let folded = &html[..summary_end];
    assert!(
        folded.contains(r#"<p class="game-observation">经济决定上限</p>"#),
        "折叠态观察应为纯文本：{folded}"
    );
    assert!(
        !folded.contains("**"),
        "折叠态不该出现 Markdown 标记：{folded}"
    );
    assert!(!folded.contains("<img"), "折叠态不该出现图片：{folded}");
    // 小「i」的 title 也是去标记的纯文本
    assert!(
        folded.contains(r#"title="诚实边界：仅玩 mod 未制作""#),
        "{folded}"
    );

    // 展开态：强调 / 列表 / 本地插图（路径改写成 /games/<id>/…）
    assert!(html.contains("<strong>经济</strong>决定上限"), "{html}");
    assert!(
        html.contains(r#"<img src="/games/stellaris/crisis.png" alt="时间线" />"#),
        "{html}"
    );
    assert!(html.contains("<li>后期操作密度高</li>"), "{html}");
    assert!(html.contains("<strong>仅</strong>玩 mod 未制作"), "{html}");
    assert!(
        html.contains("<li><p>资源循环的<strong>负反馈</strong></p></li>"),
        "{html}"
    );

    // `notes`（拆解长文）不在卡片里渲染：它在自己的拆解页（见 breakdown_page 的用例）
    assert!(!html.contains("ech.png"), "notes 不该出现在卡片里：{html}");
    assert!(!html.contains("<h2>系统耦合</h2>"), "{html}");
}

/// 覆盖项：不用 `<details>`、不显示展开 / 拆解按钮，用弱化样式与「覆盖」徽章。
#[test]
fn test_game_card_should_render_cover_item_without_details() {
    let card = util::GameCard {
        id: "nfs-hp".to_string(),
        name: "极品飞车14：热力追踪".to_string(),
        priority_label: "覆盖".to_string(),
        priority_class: "cover",
        cover_only: true,
        folded_meta: "动作反馈 · 已通关 · 20–100h".to_string(),
        observation: "漂移上手容易精通难；不单独拆解".to_string(),
        breakdown_url: "/games/nfs-hp/index.html".to_string(),
        data: vec![("priority".to_string(), "覆盖列表".to_string())],
        ..Default::default()
    };
    let html = util::game_card(&card);

    assert!(html.starts_with(r#"<li class="games-item games-item-cover" id="game-nfs-hp""#));
    assert!(!html.contains("<details"), "覆盖项不应有折叠结构");
    assert!(!html.contains("game-fold-hint"), "覆盖项不显示展开提示");
    assert!(!html.contains("game-breakdown"), "覆盖项不显示拆解按钮");
    assert!(html.contains(r#"<span class="game-priority games-priority-cover">覆盖</span>"#));
    assert!(html.contains(r#"data-priority="覆盖列表""#));
    assert!(html.contains(r#"<p class="game-observation">漂移上手容易精通难；不单独拆解</p>"#));
}

/// 从 `GameEntry` 组装视图：中英文名都进 `data-name`，封面落到站点根绝对 URL，
/// 未写优先级（默认覆盖列表）时按覆盖项渲染。
#[test]
fn test_game_card_should_assemble_from_entry() {
    let entry = data::GameEntry {
        id: "stellaris".to_string(),
        name: "群星".to_string(),
        name_en: "Stellaris".to_string(),
        platform: "PC".to_string(),
        year: Some(2016),
        role_fit: vec![data::RoleFit::System],
        play_status: Some(data::PlayStatus::Ongoing),
        hours_band: Some(data::HoursBandValue {
            band: data::HoursBand::Over500,
            estimated: true,
        }),
        honesty_note: "仅玩 mod".to_string(),
        cover: "cover.jpg".to_string(),
        ..Default::default()
    };

    let card = util::GameCard::from_entry(&entry);

    assert_eq!(card.cover_url, "/games/stellaris/cover.jpg");
    assert!(
        card.cover_only,
        "未写 priority 时默认「覆盖列表」→ 视为覆盖项"
    );
    assert_eq!(card.priority_label, "覆盖");
    assert!(card
        .folded_meta
        .contains("系统/数值/技术策划 · 进行中 · 500h+（估）"));
    let field = |key: &str| {
        card.data
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    };
    assert_eq!(field("name"), Some("群星 stellaris"));
    assert_eq!(field("role"), Some("系统/数值/技术策划"));
    assert_eq!(field("status"), Some("进行中"));
    assert_eq!(field("hours"), Some("500h+"));
    assert_eq!(field("honesty"), Some("true"));
}

/// 拆解页由 `has_breakdown` 开关控制：开了且不是覆盖项 → `/games/<id>/index.html`；
/// 没开或属于覆盖项 → 空（卡片上也就没有「拆解 →」按钮）。
#[test]
fn test_game_card_should_assemble_breakdown_page_url_only_when_enabled() {
    let enabled = data::GameEntry {
        id: "stellaris".to_string(),
        name: "群星".to_string(),
        priority: data::Priority::Main,
        has_breakdown: true,
        ..Default::default()
    };
    assert_eq!(
        util::GameCard::from_entry(&enabled).breakdown_url,
        "/games/stellaris/index.html"
    );

    let switch_off = data::GameEntry {
        id: "stellaris".to_string(),
        name: "群星".to_string(),
        priority: data::Priority::Main,
        ..Default::default()
    };
    assert_eq!(
        util::GameCard::from_entry(&switch_off).breakdown_url,
        "",
        "没开 has_breakdown 就不生成拆解页"
    );

    let cover_item = data::GameEntry {
        id: "stellaris".to_string(),
        name: "群星".to_string(),
        priority: data::Priority::Cover,
        has_breakdown: true,
        ..Default::default()
    };
    assert_eq!(
        util::GameCard::from_entry(&cover_item).breakdown_url,
        "",
        "覆盖项即使开了开关也没有拆解页"
    );
}

/// 拆解页：标题 / 徽章 / 事实行 / 观察 / `notes` 长文（Markdown + 本地插图）/ 限制 / 边界 / 证据 /
/// 面试点 / 封面，右下角是与书本页同一套的浮动返回按钮，且整页零 JS。
#[test]
fn test_breakdown_page_should_render_article_with_return_buttons() {
    let mut card = sample_card();
    card.notes = "## 系统耦合\n\n- 第一条\n\n![证据](ech.png)".to_string();
    let page = util::breakdown_page(&card);

    // 页面外壳：标题 / 样式表 / 零 JS
    assert!(page.starts_with("<!DOCTYPE html>"));
    assert!(
        page.contains("<title>拆解：群星 - 个人自用网站</title>"),
        "{page}"
    );
    assert!(page.contains(r#"<link rel="stylesheet" href="/assets/base.css">"#));
    assert!(page.contains(r#"<link rel="stylesheet" href="/assets/games.css">"#));
    assert!(page.contains(r#"<link rel="stylesheet" href="/assets/breakdown.css">"#));
    assert!(!page.contains("site.js"), "拆解页不加载脚本（零 JS）");

    // 标题区：中文名 / 英文名 / 优先级徽章 / 机制标签
    assert!(page.contains(r#"<h1 class="breakdown-title">群星</h1>"#));
    assert!(page.contains(r#"<p class="breakdown-name-en">Stellaris</p>"#));
    assert!(page.contains(r#"<span class="game-priority games-priority-main">主拆解</span>"#));
    assert!(page.contains(r#"<span class="game-tag">复杂系统耦合</span>"#));

    // 事实行与一句话观察
    assert!(page.contains(r#"<div class="game-fact"><dt>平台</dt><dd>PC</dd></div>"#));
    assert!(page.contains(r#"<span class="game-block-label">一句话观察</span>"#));

    // 拆解长文（= notes）：作为文章主体渲染，本地插图改写成 /games/<id>/…
    assert!(page.contains(r#"<article class="breakdown-body game-prose">"#));
    assert!(page.contains("<h2>系统耦合</h2>"));
    assert!(page.contains("<li>第一条</li>"));
    assert!(page.contains(r#"<img src="/games/stellaris/ech.png" alt="证据" />"#));

    // 其余块：限制 / 诚实边界 / 证据 / 面试点 / 封面大图
    assert!(page.contains(r#"<span class="game-block-label">限制 / 代价</span>"#));
    assert!(page.contains(r#"<div class="game-block game-block-honesty">"#));
    assert!(page.contains(
        r#"<a class="game-evidence-link" href="/games/stellaris/img/ach.png">成就截图</a>"#
    ));
    assert!(page.contains("<li><p>系统耦合</p></li>"));
    assert!(page.contains(r#"<img class="game-cover-large" src="/games/stellaris/cover.jpg""#));

    // 右下角浮动按钮：与书本页同一套（上 = 返回游戏列表，下 = 返回首页）
    assert!(page.contains("position:fixed;right:16px;bottom:16px"));
    assert!(page.contains("← 返回游戏列表"));
    assert!(page.contains("← 返回首页"));
    let games_link = page
        .find(r#"href="/games/" target="_top""#)
        .expect("应有返回游戏列表按钮");
    let home_link = page
        .find(r#"href="/" target="_top""#)
        .expect("应有返回首页按钮");
    assert!(games_link < home_link, "返回游戏列表在上、返回首页在下");
}

/// 通用浮动按钮组：按传入顺序自上而下渲染，固定右下角，带 `target="_top"`。
#[test]
fn test_floating_nav_snippet_should_render_links_in_order() {
    let snippet = util::floating_nav_snippet(&[("/games/", "← 返回游戏列表"), ("/", "← 返回首页")]);

    assert!(snippet.contains("position:fixed;right:16px;bottom:16px"));
    assert_eq!(
        snippet.matches("<a ").count(),
        2,
        "应正好两个链接：{snippet}"
    );
    assert!(snippet.contains(r#"href="/games/" target="_top""#));
    assert!(snippet.contains(r#"href="/" target="_top""#));
    let first = snippet.find("← 返回游戏列表").expect("应含返回游戏列表");
    let second = snippet.find("← 返回首页").expect("应含返回首页");
    assert!(first < second, "链接按传入顺序渲染（自上而下）");
}

/// 筛选分组：固定顺序「优先级 → 状态 → 岗位方向 → 机制标签 → 时长」；
/// 枚举类分组只列出现过的取值并保持枚举顺序，机制标签按出现次数降序。
#[test]
fn test_game_facets_should_aggregate_from_games() {
    let first = data::GameEntry {
        id: "a".to_string(),
        name: "A".to_string(),
        mechanism_tags: vec!["资源循环".to_string(), "长线养成".to_string()],
        role_fit: vec![data::RoleFit::Level],
        play_status: Some(data::PlayStatus::Ongoing),
        hours_band: Some(data::HoursBandValue {
            band: data::HoursBand::Over500,
            estimated: false,
        }),
        ..Default::default()
    };
    let second = data::GameEntry {
        id: "b".to_string(),
        name: "B".to_string(),
        mechanism_tags: vec!["资源循环".to_string()],
        play_status: Some(data::PlayStatus::Completed),
        ..Default::default()
    };

    let facets = util::game_facets(&[first, second]);
    let keys: Vec<&str> = facets.iter().map(|facet| facet.key).collect();
    assert_eq!(
        keys,
        vec!["priority", "status", "role", "mechanism", "hours"]
    );
    assert_eq!(facets[0].values.len(), 3, "优先级三项恒定出现");
    // 枚举顺序：已通关 在 进行中 之前（与 PlayStatus::ALL 一致）
    assert_eq!(
        facets[1].values,
        vec!["已通关".to_string(), "进行中".to_string()]
    );
    assert_eq!(facets[2].values, vec!["关卡/战斗".to_string()]);
    assert_eq!(
        facets[3].values,
        vec!["资源循环".to_string(), "长线养成".to_string()],
        "出现次数多的机制标签排前面"
    );
    assert_eq!(facets[4].values, vec!["500h+".to_string()]);
}

/// 没有任何卡片使用机制标签 / 岗位时，这两组整组不渲染（避免出现勾了也没用的空组）。
#[test]
fn test_game_facets_should_skip_unused_groups() {
    let entry = data::GameEntry {
        id: "a".to_string(),
        name: "A".to_string(),
        ..Default::default()
    };

    let facets = util::game_facets(&[entry]);
    let keys: Vec<&str> = facets.iter().map(|facet| facet.key).collect();
    assert_eq!(keys, vec!["priority"]);
}

/// 游戏页：facet 复选框默认全选、卡片按传入顺序输出、计数与空态。
#[test]
fn test_games_page_should_render_facets_and_cards() {
    let facets = [util::GameFacet {
        key: "priority",
        title: "优先级",
        values: vec!["主拆解".to_string(), "覆盖列表".to_string()],
    }];
    let cards = [
        util::GameCard {
            id: "stellaris".to_string(),
            name: "群星".to_string(),
            priority_label: "主拆解".to_string(),
            priority_class: "main",
            ..Default::default()
        },
        util::GameCard {
            id: "nfs".to_string(),
            name: "极品飞车".to_string(),
            priority_label: "覆盖".to_string(),
            priority_class: "cover",
            cover_only: true,
            ..Default::default()
        },
    ];
    let page = util::games_page(&facets, &cards);

    assert!(page
        .contains(r#"<input type="checkbox" data-facet="priority" data-value="主拆解" checked>"#));
    assert!(page.contains(
        r#"<input type="checkbox" data-facet="priority" data-value="覆盖列表" checked>"#
    ));
    assert!(page.contains(r#"<span class="games-facet-title">优先级</span>"#));
    assert!(page.contains(r#"id="game-stellaris""#));
    assert!(page.contains(r#"id="game-nfs""#));
    // 卡片顺序与传入顺序一致
    let first = page.find(r#"id="game-stellaris""#).unwrap();
    let second = page.find(r#"id="game-nfs""#).unwrap();
    assert!(first < second, "卡片应按传入顺序输出");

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
