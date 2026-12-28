//! 极简本地 HTTP 服务：只监听 `127.0.0.1`，提供编辑器页面与 JSON API。
//!
//! 路由一览：
//! + `GET  /`、`/app.js`、`/app.css`：编辑器前端（`include_str!` 内嵌）
//! + `GET  /assets/base.css`、`/assets/games.css`：复用站点样式，预览才和线上一致
//! + `GET  /api/games`：卡片列表
//! + `POST /api/games`：新建卡片
//! + `GET  /api/games/<id>`：读一张卡片（表单值 + 下拉选项 + 预览 HTML）
//! + `POST /api/games/<id>`：校验 +（`dry_run` 为假时）保存
//! + `POST /api/games/<id>/cover`：上传封面（请求体是图片原始字节）
//! + `POST /api/games/<id>/image?name=<原始文件名>`：上传正文插图（Markdown 里 `![](文件名)` 用）
//! + `GET  /games/<id>/<file>`：预览用本地图片（封面 / 证据图 / 正文插图）

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use log::{info, warn};
use serde::Deserialize;
use serde_json::{json, Value};
use tiny_http::{Header, Method, Response, Server, StatusCode};

use crate::data::{GameEntry, HoursBand, PlayStatus, Priority, RoleFit};
use crate::form::{self, CardForm};
use crate::markdown;
use crate::store;
use crate::util;

/// 请求体上限：封面图片也走这里，给到 8 MB。
const MAX_BODY_BYTES: usize = 8 * 1024 * 1024;

/// 编辑器前端（编译期内嵌，运行时不依赖工作目录）。
const INDEX_HTML: &str = include_str!("web/index.html");
const APP_JS: &str = include_str!("web/app.js");
const APP_CSS: &str = include_str!("web/app.css");
/// 站点样式：直接内嵌站点里的文件，预览与线上共用同一份 CSS。
const BASE_CSS: &str = include_str!("../../../webpage/assets/base.css");
const GAMES_CSS: &str = include_str!("../../../webpage/assets/games.css");

/// 一次 HTTP 响应的类型别名（`tiny_http` 的响应体统一是内存里的字节）。
type HttpResponse = Response<Cursor<Vec<u8>>>;

/// 启动服务：一直阻塞在当前线程，直到进程被终止。
pub fn serve(games_dir: PathBuf, port: u16) -> Result<(), String> {
    let server = Server::http(("127.0.0.1", port))
        .map_err(|err| format!("监听 127.0.0.1:{port} 失败：{err}"))?;

    // 用户界面的正常输出走标准输出；日志只留诊断信息（见 rustweb 编码规范）
    println!("游戏卡片编辑器已启动：http://127.0.0.1:{port}/");
    println!("游戏目录：{}", games_dir.display());
    println!("按 Ctrl+C 结束。");
    info!("listening on 127.0.0.1:{port}");

    for mut request in server.incoming_requests() {
        let method = request.method().clone();
        let url = request.url().to_string();
        let mut body = Vec::new();
        // 多读 1 字节用来判断「是不是超了上限」，避免把超大请求整个读进内存
        if let Err(err) = request
            .as_reader()
            .take(MAX_BODY_BYTES as u64 + 1)
            .read_to_end(&mut body)
        {
            warn!("读取请求体失败：{err}");
        }
        let response = if body.len() > MAX_BODY_BYTES {
            error_response(413, "请求体太大（上限 8 MB）")
        } else {
            route(&games_dir, &method, &url, &body)
        };
        if let Err(err) = request.respond(response) {
            warn!("回写响应失败：{err}");
        }
    }
    Ok(())
}

/// 按「方法 + 路径分段」分发请求（只有十来条路由，手写即可）。
fn route(games_dir: &Path, method: &Method, url: &str, body: &[u8]) -> HttpResponse {
    let (path, query) = match url.split_once('?') {
        Some((path, query)) => (path, query),
        None => (url, ""),
    };
    let segments: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();

    match (method, segments.as_slice()) {
        (Method::Get, []) => text_response(200, "text/html; charset=utf-8", INDEX_HTML),
        (Method::Get, ["app.js"]) => text_response(200, "text/javascript; charset=utf-8", APP_JS),
        (Method::Get, ["app.css"]) => text_response(200, "text/css; charset=utf-8", APP_CSS),
        (Method::Get, ["assets", "base.css"]) => {
            text_response(200, "text/css; charset=utf-8", BASE_CSS)
        }
        (Method::Get, ["assets", "games.css"]) => {
            text_response(200, "text/css; charset=utf-8", GAMES_CSS)
        }
        (Method::Get, ["api", "games"]) => api_list(games_dir),
        (Method::Post, ["api", "games"]) => api_create(games_dir, body),
        (Method::Get, ["api", "games", id]) => api_get(games_dir, id),
        (Method::Post, ["api", "games", id]) => api_save(games_dir, id, body),
        (Method::Post, ["api", "games", id, "cover"]) => api_upload_cover(games_dir, id, body),
        (Method::Post, ["api", "games", id, "image"]) => {
            api_upload_image(games_dir, id, query, body)
        }
        (Method::Get, ["games", id, file]) => api_asset(games_dir, id, file),
        _ => error_response(404, &format!("没有这个地址：{method} {path}")),
    }
}

/// 造一个 JSON 响应（`Content-Type: application/json; charset=utf-8`）。
fn json_response(status: u16, payload: &Value) -> HttpResponse {
    let body = payload.to_string().into_bytes();
    with_header(
        Response::from_data(body),
        status,
        "application/json; charset=utf-8",
    )
}

/// 造一个文本响应（HTML / JS / CSS）。
fn text_response(status: u16, content_type: &str, text: &str) -> HttpResponse {
    with_header(
        Response::from_data(text.as_bytes().to_vec()),
        status,
        content_type,
    )
}

/// 统一的错误响应：`{"ok": false, "messages": [{"level": "error", "text": ...}]}`。
fn error_response(status: u16, text: &str) -> HttpResponse {
    json_response(
        status,
        &json!({ "ok": false, "messages": [message("error", text)] }),
    )
}

/// 校验失败的响应：逐条错误一起返回（前端一次列全，不用改一条存一次）。
fn validation_response(errors: &[String]) -> HttpResponse {
    let messages: Vec<Value> = errors.iter().map(|text| message("error", text)).collect();
    json_response(422, &json!({ "ok": false, "messages": messages }))
}

/// 一条给前端展示的消息（`level` 取 `error` / `warn`）。
fn message(level: &str, text: &str) -> Value {
    json!({ "level": level, "text": text })
}

/// 给响应贴上状态码与 `Content-Type`。
fn with_header(response: HttpResponse, status: u16, content_type: &str) -> HttpResponse {
    let header = Header::from_bytes(&b"Content-Type"[..], content_type.as_bytes())
        .expect("固定的 header 不会解析失败");
    response
        .with_status_code(StatusCode(status))
        .with_header(header)
}

/// `GET /api/games`：左侧列表（id + 中文名）。
fn api_list(games_dir: &Path) -> HttpResponse {
    let games: Vec<Value> = store::list(games_dir)
        .into_iter()
        .map(|game| json!({ "id": game.id, "name": game.name }))
        .collect();
    json_response(200, &json!({ "ok": true, "games": games }))
}

/// `GET /api/games/<id>`：一张卡片的表单值 + 选项 + 预览。
fn api_get(games_dir: &Path, id: &str) -> HttpResponse {
    match store::load(games_dir, id) {
        Ok(entry) => json_response(200, &game_payload(&entry, &[])),
        Err(err) => error_response(404, &err),
    }
}

/// `POST /api/games`：新建卡片（`{ "id": "...", "name": "..." }`）。
fn api_create(games_dir: &Path, body: &[u8]) -> HttpResponse {
    let request: CreateRequest = match serde_json::from_slice(body) {
        Ok(request) => request,
        Err(err) => return error_response(400, &format!("请求体不是合法 JSON：{err}")),
    };
    if let Err(err) = store::create(games_dir, &request.id, &request.name) {
        return error_response(422, &err);
    }
    match store::load(games_dir, request.id.trim()) {
        Ok(entry) => json_response(200, &game_payload(&entry, &[])),
        Err(err) => error_response(500, &err),
    }
}

/// `POST /api/games/<id>`：校验（`dry_run = true` 时只出预览、不写盘）+ 保存。
fn api_save(games_dir: &Path, id: &str, body: &[u8]) -> HttpResponse {
    let request: SaveRequest = match serde_json::from_slice(body) {
        Ok(request) => request,
        Err(err) => return error_response(400, &format!("请求体不是合法 JSON：{err}")),
    };
    if request.dry_run {
        // 实时预览走这条路：只校验 + 渲染，不碰磁盘
        return match request.form.to_entry(id) {
            Ok(entry) => {
                let warnings =
                    with_missing_image_warnings(games_dir, &entry, form::warnings(&entry));
                json_response(200, &game_payload(&entry, &warnings))
            }
            Err(errors) => validation_response(&errors),
        };
    }
    match store::save(games_dir, id, &request.form) {
        Ok(saved) => {
            let warnings = with_missing_image_warnings(games_dir, &saved.entry, saved.warnings);
            json_response(200, &game_payload(&saved.entry, &warnings))
        }
        Err(errors) => validation_response(&errors),
    }
}

/// `POST /api/games/<id>/cover`：请求体是图片原始字节，转码后存成 `cover.jpg`。
fn api_upload_cover(games_dir: &Path, id: &str, body: &[u8]) -> HttpResponse {
    if let Err(err) = store::save_cover(games_dir, id, body) {
        return error_response(422, &err);
    }
    match store::load(games_dir, id) {
        Ok(entry) => json_response(200, &game_payload(&entry, &[])),
        Err(err) => error_response(500, &err),
    }
}

/// `POST /api/games/<id>/image?name=<原始文件名>`：上传正文插图，返回保存后的文件名。
fn api_upload_image(games_dir: &Path, id: &str, query: &str, body: &[u8]) -> HttpResponse {
    let name_hint = query_param(query, "name").unwrap_or_default();
    match store::save_image(games_dir, id, &name_hint, body) {
        Ok(file) => json_response(200, &json!({ "ok": true, "file": file })),
        Err(err) => error_response(422, &err),
    }
}

/// 从查询串里取一个参数（只做朴素的 `k=v` 拆分与 percent-decode，本地工具够用）。
fn query_param(query: &str, key: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        (name == key).then(|| percent_decode(value))
    })
}

/// 解开查询参数里的 percent-encoding（前端用 `encodeURIComponent` 传原始文件名）。
fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[index + 1..index + 3]) {
                if let Ok(byte) = u8::from_str_radix(hex, 16) {
                    out.push(byte);
                    index += 3;
                    continue;
                }
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// 字段级提醒 + 缺图提醒：都只提醒、不拦保存。
fn with_missing_image_warnings(
    games_dir: &Path,
    entry: &GameEntry,
    base: Vec<String>,
) -> Vec<String> {
    let mut warnings = base;
    warnings.extend(missing_image_warnings(games_dir, entry));
    warnings
}

/// 检查长文本（Markdown）里引用的本地图片是否真的存在，缺的列成提醒。
fn missing_image_warnings(games_dir: &Path, entry: &GameEntry) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for text in [
        &entry.one_line_observation,
        &entry.limitation,
        &entry.honesty_note,
        &entry.notes,
    ] {
        for name in markdown::local_image_targets(text) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    for point in &entry.interview_points {
        for name in markdown::local_image_targets(point) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
        .into_iter()
        .filter(|name| !games_dir.join(&entry.id).join(name).is_file())
        .map(|name| {
            format!(
                "正文引用了不存在的图片 {name}：用「插入图片」上传，会存到 games/{}/{name}",
                entry.id
            )
        })
        .collect()
}

/// `GET /games/<id>/<file>`：预览所需的本地图片。
fn api_asset(games_dir: &Path, id: &str, file: &str) -> HttpResponse {
    match store::read_asset(games_dir, id, file) {
        Ok((bytes, content_type)) => with_header(Response::from_data(bytes), 200, content_type),
        Err(err) => error_response(404, &err),
    }
}

/// 组装前端需要的整包数据：表单值、枚举选项、卡片预览 HTML、提醒消息。
fn game_payload(entry: &GameEntry, warnings: &[String]) -> Value {
    let messages: Vec<Value> = warnings.iter().map(|text| message("warn", text)).collect();
    json!({
        "ok": true,
        "id": entry.id,
        "form": CardForm::from_entry(entry),
        "options": {
            "priority": Priority::ALL.iter().map(|item| item.as_str()).collect::<Vec<_>>(),
            "play_status": PlayStatus::ALL.iter().map(|item| item.as_str()).collect::<Vec<_>>(),
            "role_fit": RoleFit::ALL.iter().map(|item| item.as_str()).collect::<Vec<_>>(),
            "hours_band": HoursBand::ALL.iter().map(|item| item.as_str()).collect::<Vec<_>>(),
        },
        "preview_html": preview_html(entry),
        "messages": messages,
    })
}

/// 单张卡片的预览 HTML：直接复用站点构建脚本的 [`util::game_card`]，
/// 保证编辑器里看到的与线上是同一份模板。
fn preview_html(entry: &GameEntry) -> String {
    let card = util::GameCard::from_entry(entry);
    format!(
        "<ul class=\"games-list\">\n{}\n</ul>",
        util::game_card(&card)
    )
}

/// `POST /api/games` 的请求体。
#[derive(Deserialize)]
struct CreateRequest {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
}

/// `POST /api/games/<id>` 的请求体：`dry_run` 为真时只校验 + 预览，不写盘。
#[derive(Deserialize)]
struct SaveRequest {
    #[serde(default)]
    form: CardForm,
    #[serde(default)]
    dry_run: bool,
}
