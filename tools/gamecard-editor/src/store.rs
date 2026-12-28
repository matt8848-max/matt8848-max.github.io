//! 卡片文件的读写：`games/<id>/card.toml` 与同目录的静态资源（封面 / 证据图）。
//!
//! 校验与 TOML 渲染在 [`crate::form`] 里完成，这里只管「落到磁盘上」与「从哪里读」。

use std::path::{Path, PathBuf};

use log::info;

use crate::data::{self, GameEntry};
use crate::form::{self, CardForm};

/// 卡片数据文件固定叫 `card.toml`（`<id>` 由目录名给出）。
const CARD_FILE: &str = "card.toml";

/// 封面文件名固定为 `cover.jpg`：编辑器上传时统一转码成 JPEG。
const COVER_FILE: &str = "cover.jpg";

/// 封面最大宽度：够用就好，免得仓库里塞进几 MB 的大图。
const MAX_COVER_WIDTH: u32 = 800;

/// 正文插图（Markdown 里的 `![](文件名)`）最大宽度：比封面宽一些，截图才看得清。
const MAX_INLINE_IMAGE_WIDTH: u32 = 1200;

/// 封面 JPEG 质量（与文章配图的压缩取向一致）。
const COVER_QUALITY: u8 = 82;

/// 列表里的一个游戏（只够渲染左侧列表）。
pub struct GameSummary {
    /// 目录名（= 卡片 id）
    pub id: String,
    /// 中文名
    pub name: String,
}

/// 保存成功后的结果：落盘后的卡片 + 需要提醒用户的消息。
pub struct Saved {
    /// 解析后的卡片（保证站点读得进去）
    pub entry: GameEntry,
    /// 建议性提醒（不阻断保存）
    pub warnings: Vec<String>,
}

/// 列出 `games/` 下所有卡片（按名称升序）。
pub fn list(games_dir: &Path) -> Vec<GameSummary> {
    let mut warnings = Vec::new();
    let mut games = data::load_games(games_dir, &mut warnings);
    // 读取告警是给开发者的诊断信息，交给日志而不是 UI
    for message in &warnings {
        log::warn!("{message}");
    }
    games.sort_by(|a, b| a.name.cmp(&b.name));
    games
        .into_iter()
        .map(|game| GameSummary {
            id: game.id,
            name: game.name,
        })
        .collect()
}

/// 读取单张卡片。
pub fn load(games_dir: &Path, id: &str) -> Result<GameEntry, String> {
    if !is_safe_id(id) {
        return Err(format!("非法的卡片 id：{id:?}"));
    }
    let path = card_path(games_dir, id);
    let text = std::fs::read_to_string(&path)
        .map_err(|err| format!("读取 {} 失败：{err}", path.display()))?;
    let mut entry: GameEntry =
        toml::from_str(&text).map_err(|err| format!("解析 {} 失败：{err}", path.display()))?;
    // `id` 不写进 card.toml，由目录名注入（与站点构建脚本一致）
    entry.id = id.to_string();
    Ok(entry)
}

/// 校验并保存卡片；校验失败返回逐条错误信息，不碰磁盘。
pub fn save(games_dir: &Path, id: &str, form: &CardForm) -> Result<Saved, Vec<String>> {
    if !is_safe_id(id) {
        return Err(vec![format!("非法的卡片 id：{id:?}")]);
    }
    let entry = form.to_entry(id)?;
    let path = card_path(games_dir, id);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| vec![format!("创建 {} 失败：{err}", parent.display())])?;
    }
    std::fs::write(&path, form.render_toml())
        .map_err(|err| vec![format!("写入 {} 失败：{err}", path.display())])?;
    info!("已保存 {}", path.display());
    Ok(Saved {
        warnings: form::warnings(&entry),
        entry,
    })
}

/// 新建卡片：id 必须是 ASCII 小写短名且不重名，只写入最小 `card.toml`（只有 name）。
pub fn create(games_dir: &Path, id: &str, name: &str) -> Result<(), String> {
    let id = id.trim();
    let name = name.trim();
    if !is_safe_id(id) {
        return Err(format!(
            "目录名（id）只能用小写字母、数字与 `-`，收到：{id:?}"
        ));
    }
    if name.is_empty() {
        return Err("中文名不能为空".to_string());
    }
    let dir = games_dir.join(id);
    if dir.exists() {
        return Err(format!(
            "{} 已存在：换个 id，或直接编辑已有卡片",
            dir.display()
        ));
    }
    std::fs::create_dir_all(&dir).map_err(|err| format!("创建 {} 失败：{err}", dir.display()))?;
    let form = CardForm {
        name: name.to_string(),
        ..CardForm::default()
    };
    let path = dir.join(CARD_FILE);
    std::fs::write(&path, form.render_toml())
        .map_err(|err| format!("写入 {} 失败：{err}", path.display()))?;
    info!("已新建 {}", path.display());
    Ok(())
}

/// 保存封面：解码上传的图片 → 限宽 [`MAX_COVER_WIDTH`] → 存成 `cover.jpg`，
/// 并把卡片里的 `cover` 字段补成 `cover.jpg`（这样预览与线上都能引用到它）。
pub fn save_cover(games_dir: &Path, id: &str, bytes: &[u8]) -> Result<(), String> {
    if !is_safe_id(id) {
        return Err(format!("非法的卡片 id：{id:?}"));
    }
    if bytes.is_empty() {
        return Err("封面内容为空".to_string());
    }
    let image = image::load_from_memory(bytes).map_err(|err| format!("不是能识别的图片：{err}"))?;
    let rgb = image.to_rgb8();
    // 超过最大宽度才缩放：小图原样保留，避免白白损失清晰度
    let resized = if rgb.width() > MAX_COVER_WIDTH {
        let height = (f64::from(rgb.height()) * f64::from(MAX_COVER_WIDTH) / f64::from(rgb.width()))
            .round()
            .max(1.0) as u32;
        image::imageops::resize(
            &rgb,
            MAX_COVER_WIDTH,
            height,
            image::imageops::FilterType::Lanczos3,
        )
    } else {
        rgb
    };

    let dir = games_dir.join(id);
    std::fs::create_dir_all(&dir).map_err(|err| format!("创建 {} 失败：{err}", dir.display()))?;
    let path = dir.join(COVER_FILE);
    let file = std::fs::File::create(&path)
        .map_err(|err| format!("写入 {} 失败：{err}", path.display()))?;
    let mut writer = std::io::BufWriter::new(file);
    let mut encoder =
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut writer, COVER_QUALITY);
    encoder
        .encode_image(&resized)
        .map_err(|err| format!("编码封面失败：{err}"))?;
    // 先落盘再改 card.toml，免得卡片指向一张没写成功的图
    drop(writer);

    let mut entry = load(games_dir, id)?;
    if entry.cover.trim() != COVER_FILE {
        entry.cover = COVER_FILE.to_string();
        let form = CardForm::from_entry(&entry);
        std::fs::write(card_path(games_dir, id), form.render_toml())
            .map_err(|err| format!("更新 card.toml 失败：{err}"))?;
    }
    info!("已保存封面 {}", path.display());
    Ok(())
}

/// 保存正文插图（Markdown 里用 `![](文件名)` 引用）：解码上传的图片 → 限宽
/// [`MAX_INLINE_IMAGE_WIDTH`] → 存到 `games/<id>/<文件名>`，返回最终文件名。
///
/// PNG 输入保持 PNG（截图里的文字更清晰），其余统一转 JPEG；文件名清洗成 ASCII 短名，
/// 重名自动追加 `-2`、`-3`…（返回的名字就是 Markdown 里该写的文件名）。
pub fn save_image(
    games_dir: &Path,
    id: &str,
    name_hint: &str,
    bytes: &[u8],
) -> Result<String, String> {
    if !is_safe_id(id) {
        return Err(format!("非法的卡片 id：{id:?}"));
    }
    if bytes.is_empty() {
        return Err("图片内容为空".to_string());
    }
    let original = image::guess_format(bytes).map_err(|err| format!("不是能识别的图片：{err}"))?;
    let extension = match original {
        image::ImageFormat::Png => "png",
        _ => "jpg",
    };
    let image = image::load_from_memory(bytes).map_err(|err| format!("不是能识别的图片：{err}"))?;
    // 超宽才缩放：小图原样保留，避免白白损失清晰度
    let resized = if image.width() > MAX_INLINE_IMAGE_WIDTH {
        let height = (f64::from(image.height()) * f64::from(MAX_INLINE_IMAGE_WIDTH)
            / f64::from(image.width()))
        .round()
        .max(1.0) as u32;
        // 高度已经按比例算过了，这里用 `resize_exact`：`resize` 还会再按比例缩一次，
        // 取整后的高度会让宽度悄悄变小
        image.resize_exact(
            MAX_INLINE_IMAGE_WIDTH,
            height,
            image::imageops::FilterType::Lanczos3,
        )
    } else {
        image
    };

    let dir = games_dir.join(id);
    std::fs::create_dir_all(&dir).map_err(|err| format!("创建 {} 失败：{err}", dir.display()))?;
    let stem = slug_file_stem(name_hint);
    let mut file_name = format!("{stem}.{extension}");
    let mut index = 2;
    while dir.join(&file_name).exists() {
        file_name = format!("{stem}-{index}.{extension}");
        index += 1;
    }
    let path = dir.join(&file_name);

    match extension {
        "png" => {
            resized
                .save_with_format(&path, image::ImageFormat::Png)
                .map_err(|err| format!("写入 {} 失败：{err}", path.display()))?;
        }
        _ => {
            let rgb = resized.to_rgb8();
            let file = std::fs::File::create(&path)
                .map_err(|err| format!("写入 {} 失败：{err}", path.display()))?;
            let mut writer = std::io::BufWriter::new(file);
            let mut encoder =
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut writer, COVER_QUALITY);
            encoder
                .encode_image(&rgb)
                .map_err(|err| format!("编码插图失败：{err}"))?;
        }
    }
    info!("已保存正文插图 {}", path.display());
    Ok(file_name)
}

/// 把上传时的原始文件名清洗成 ASCII 文件名主干（不含扩展名）：小写字母 / 数字 / `_` 保留，
/// 其它字符折叠成 `-`；清洗后为空则回退成 `img`（纯中文文件名很常见）。
fn slug_file_stem(name_hint: &str) -> String {
    let stem = Path::new(name_hint.trim())
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();
    let mut slug = String::new();
    for ch in stem.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() || lower == '_' {
            slug.push(lower);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let trimmed = slug.trim_matches('-');
    if trimmed.is_empty() {
        "img".to_string()
    } else {
        trimmed.to_string()
    }
}

/// 读取游戏目录下的静态资源（封面 / 证据图）。
///
/// 只接受单层文件名（不含 `/`、`\`、`..`），避免把请求变成任意文件读取；
/// 返回字节与对应的 `Content-Type`。
pub fn read_asset(
    games_dir: &Path,
    id: &str,
    file: &str,
) -> Result<(Vec<u8>, &'static str), String> {
    if !is_safe_id(id) {
        return Err(format!("非法的卡片 id：{id:?}"));
    }
    if file.is_empty() || file.contains('/') || file.contains('\\') || file.contains("..") {
        return Err(format!("非法的文件名：{file:?}"));
    }
    let path = games_dir.join(id).join(file);
    let bytes =
        std::fs::read(&path).map_err(|err| format!("读取 {} 失败：{err}", path.display()))?;
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let content_type = match extension.as_str() {
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        _ => "image/jpeg",
    };
    Ok((bytes, content_type))
}

/// 卡片文件路径：`<games_dir>/<id>/card.toml`。
fn card_path(games_dir: &Path, id: &str) -> PathBuf {
    games_dir.join(id).join(CARD_FILE)
}

/// 校验 id：非空且只含 ASCII 小写字母、数字与 `-`（它同时是目录名，顺带挡住路径穿越）。
fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 唯一的临时 games 目录（进程号 + 名称），测试结束即删除。
    fn temp_games_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gamecard-editor-store-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// 保存 → 读取的往返：写出的文件能被 `data::load_games` 读回，且 id 取自目录名。
    #[test]
    fn test_store_should_save_and_load_card() {
        let dir = temp_games_dir("save-load");
        let form = CardForm {
            name: "示例游戏".to_string(),
            priority: "补充案例".to_string(),
            mechanism_tags: "资源循环".to_string(),
            one_line_observation: "一句话观察".to_string(),
            ..CardForm::default()
        };

        let saved = save(&dir, "sample", &form).expect("应保存成功");
        assert_eq!(saved.entry.id, "sample");
        // 没填岗位 → 应给一条提醒（不阻断保存）
        assert!(saved.warnings.iter().any(|text| text.contains("role_fit")));

        let games = list(&dir);
        let loaded = load(&dir, "sample").expect("应能读回");
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(games.len(), 1);
        assert_eq!(games[0].id, "sample");
        assert_eq!(loaded.name, "示例游戏");
        assert_eq!(loaded.mechanism_tags, vec!["资源循环"]);
    }

    /// 非法 id（大写 / 空 / 带斜杠 / 空格）一律拒绝：它们会变成目录名，不能越权写文件。
    #[test]
    fn test_store_should_reject_unsafe_ids() {
        let dir = temp_games_dir("unsafe");
        for id in ["", "Upper", "a/b", "..", "has space"] {
            let result = load(&dir, id);
            assert!(result.is_err(), "id {id:?} 应被拒绝");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 新建卡片：重名要报错；成功后目录里应出现 `card.toml`。
    #[test]
    fn test_store_create_should_reject_duplicate_and_write_card() {
        let dir = temp_games_dir("create");
        create(&dir, "new-game", "新游戏").expect("应创建成功");
        assert!(dir.join("new-game").join("card.toml").is_file());

        let duplicated = create(&dir, "new-game", "又一个");
        let loaded = load(&dir, "new-game").expect("应能读回");
        let _ = std::fs::remove_dir_all(&dir);

        assert!(duplicated.is_err(), "同名目录应被拒绝");
        assert_eq!(loaded.name, "新游戏");
    }

    /// 上传封面：超宽图片应被缩到上限、按比例算高度，并把 `cover` 字段写上。
    #[test]
    fn test_store_save_cover_should_write_jpeg_and_set_field() {
        let dir = temp_games_dir("cover");
        create(&dir, "cover-game", "封面测试").expect("应创建成功");

        // 生成一张 1000×500 的 PNG（宽度超过 800 的上限）
        let image = image::RgbImage::from_fn(1000, 500, |x, y| {
            image::Rgb([(x % 256) as u8, (y % 256) as u8, 128])
        });
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(image)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .expect("应能编码 PNG");

        save_cover(&dir, "cover-game", &png).expect("应保存成功");
        let cover_path = dir.join("cover-game").join(COVER_FILE);
        let decoded = image::load_from_memory(&std::fs::read(&cover_path).unwrap()).unwrap();
        let entry = load(&dir, "cover-game").expect("应能读回");
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(decoded.width(), MAX_COVER_WIDTH, "超宽封面应被缩到上限");
        assert_eq!(decoded.height(), 400, "高度按比例缩放");
        assert_eq!(entry.cover, COVER_FILE);
    }

    /// 静态资源只允许单层文件名：路径穿越请求要被拒绝。
    #[test]
    fn test_store_read_asset_should_reject_nested_paths() {
        let dir = temp_games_dir("asset");
        create(&dir, "asset-game", "资源测试").expect("应创建成功");

        for file in ["", "../card.toml", "a/b.jpg", "..\\card.toml"] {
            assert!(
                read_asset(&dir, "asset-game", file).is_err(),
                "文件名 {file:?} 应被拒绝"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 上传正文插图：超宽缩放、PNG 保持 PNG、非 ASCII 名回退 `img`、重名自动加后缀。
    #[test]
    fn test_store_save_image_should_resize_and_deduplicate() {
        let dir = temp_games_dir("inline-image");
        create(&dir, "img-game", "插图测试").expect("应创建成功");

        let png = |width: u32| {
            let image = image::RgbImage::from_fn(width, 10, |x, y| {
                image::Rgb([(x % 256) as u8, (y % 256) as u8, 64])
            });
            let mut bytes = Vec::new();
            image::DynamicImage::ImageRgb8(image)
                .write_to(
                    &mut std::io::Cursor::new(&mut bytes),
                    image::ImageFormat::Png,
                )
                .expect("应能编码 PNG");
            bytes
        };

        // 纯中文文件名清洗后为空 → 回退 `img`；1300 宽应被缩到上限
        let first = save_image(&dir, "img-game", "截图.png", &png(1300)).expect("应保存成功");
        let second = save_image(&dir, "img-game", "shot.png", &png(20)).expect("应保存成功");
        let third = save_image(&dir, "img-game", "shot.png", &png(20)).expect("应保存成功");

        assert_eq!(first, "img.png", "中文文件名应回退成 img");
        assert_eq!(second, "shot.png");
        assert_eq!(third, "shot-2.png", "重名应自动加后缀");

        let saved =
            image::load_from_memory(&std::fs::read(dir.join("img-game").join(&first)).unwrap())
                .expect("应能解码保存出的 PNG");
        assert_eq!(
            saved.width(),
            MAX_INLINE_IMAGE_WIDTH,
            "超宽插图应被缩到上限"
        );

        // 非图片字节 / 空内容 / 非法 id 都要拒绝
        assert!(save_image(&dir, "img-game", "bad.png", b"not an image").is_err());
        assert!(save_image(&dir, "img-game", "bad.png", &[]).is_err());
        assert!(save_image(&dir, "Bad", "ok.png", &png(10)).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
