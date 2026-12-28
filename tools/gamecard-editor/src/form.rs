//! 卡片表单：浏览器表单 ↔ [`GameEntry`] 的互转、校验与 TOML 渲染。
//!
//! 前端把每个字段都当字符串（多选项是数组、列表用分隔符 / 换行），这样浏览器端
//! 不用关心类型；类型与枚举的校验统一在这里做，最后再把渲染出的 TOML 反序列化回
//! [`GameEntry`] 复验一遍，确保写出的文件站点构建脚本读得进去。

use serde::{Deserialize, Serialize};

use crate::data::{parse_hours_band, GameEntry, PlayStatus, Priority, RoleFit};

/// 机制标签这类「一段文本里塞多个值」的分隔符：顿号、逗号、分号、换行都算。
const LIST_SEPARATORS: [char; 5] = ['、', ',', '，', ';', '；'];

/// 卡片的表单表示：字段全是字符串（列表用分隔符 / 换行），便于前端直接绑定。
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct CardForm {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub year: String,
    /// 机制标签：顿号 / 逗号 / 换行分隔
    #[serde(default)]
    pub mechanism_tags: String,
    /// 岗位方向：多选，取值必须是 [`RoleFit::ALL`] 之一
    #[serde(default)]
    pub role_fit: Vec<String>,
    #[serde(default)]
    pub priority: String,
    #[serde(default)]
    pub play_status: String,
    /// 时长档原文（可带 `（估）` 后缀）
    #[serde(default)]
    pub hours_band: String,
    #[serde(default)]
    pub completion: String,
    #[serde(default)]
    pub difficulty_mode: String,
    #[serde(default)]
    pub score: String,
    #[serde(default)]
    pub one_line_observation: String,
    #[serde(default)]
    pub limitation: String,
    #[serde(default)]
    pub honesty_note: String,
    /// 证据链接：每行一条，`标签|地址` 或纯地址
    #[serde(default)]
    pub evidence_links: String,
    /// 面试可讲点：每行一条
    #[serde(default)]
    pub interview_points: String,
    /// 是否有拆解页（`/games/<id>/`）：开 = 生成独立页面并显示「拆解 →」按钮
    #[serde(default)]
    pub has_breakdown: bool,
    /// 拆解长文：只在拆解页里显示（Markdown，可插图）
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub cover_only: bool,
    /// 封面文件名（相对游戏目录）
    #[serde(default)]
    pub cover: String,
}

impl CardForm {
    /// 从已解析的卡片填充表单（可选值拍平成字符串，空值就是空串）。
    pub fn from_entry(game: &GameEntry) -> Self {
        CardForm {
            name: game.name.clone(),
            name_en: game.name_en.clone(),
            platform: game.platform.clone(),
            year: game.year.map(|year| year.to_string()).unwrap_or_default(),
            mechanism_tags: game.mechanism_tags.join("、"),
            role_fit: game
                .role_fit
                .iter()
                .map(|role| role.as_str().to_string())
                .collect(),
            priority: game.priority.as_str().to_string(),
            play_status: game
                .play_status
                .map(|status| status.as_str().to_string())
                .unwrap_or_default(),
            hours_band: game
                .hours_band
                .map(|value| {
                    if value.estimated {
                        format!("{}（估）", value.band.as_str())
                    } else {
                        value.band.as_str().to_string()
                    }
                })
                .unwrap_or_default(),
            completion: game.completion.clone(),
            difficulty_mode: game.difficulty_mode.clone(),
            score: game
                .score
                .map(|score| score.to_string())
                .unwrap_or_default(),
            one_line_observation: game.one_line_observation.clone(),
            limitation: game.limitation.clone(),
            honesty_note: game.honesty_note.clone(),
            evidence_links: game.evidence_links.join("\n"),
            interview_points: game.interview_points.join("\n"),
            has_breakdown: game.has_breakdown,
            notes: game.notes.clone(),
            cover_only: game.cover_only,
            cover: game.cover.clone(),
        }
    }

    /// 表单 → 卡片：逐项校验后渲染 TOML 再解析回来（等价于「站点读不读得进去」）。
    ///
    /// 校验失败返回**全部**错误信息（一次列完，省得用户改一条存一次）。
    pub fn to_entry(&self, id: &str) -> Result<GameEntry, Vec<String>> {
        let mut errors: Vec<String> = Vec::new();

        if self.name.trim().is_empty() {
            errors.push("name（中文名）必填".to_string());
        }
        if !self.year.trim().is_empty() && self.year.trim().parse::<u32>().is_err() {
            errors.push(format!(
                "year 需要是年份数字（如 2016），收到：{:?}",
                self.year.trim()
            ));
        }
        if !self.score.trim().is_empty() && self.score.trim().parse::<f64>().is_err() {
            errors.push(format!(
                "score 需要是 10 分制数字（如 8.5），收到：{:?}",
                self.score.trim()
            ));
        }
        let priority = self.priority.trim();
        if !priority.is_empty() && !Priority::ALL.iter().any(|item| item.as_str() == priority) {
            errors.push(format!(
                "priority 只能是 主拆解 / 补充案例 / 覆盖列表，收到：{priority:?}"
            ));
        }
        let status = self.play_status.trim();
        if !status.is_empty() && !PlayStatus::ALL.iter().any(|item| item.as_str() == status) {
            errors.push(format!("play_status 取值非法：{status:?}"));
        }
        if !self.hours_band.trim().is_empty() {
            if let Err(err) = parse_hours_band(self.hours_band.trim()) {
                errors.push(err);
            }
        }
        for role in &self.role_fit {
            let role = role.trim();
            if role.is_empty() {
                continue;
            }
            if !RoleFit::ALL.iter().any(|item| item.as_str() == role) {
                errors.push(format!("role_fit 取值非法：{role:?}"));
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }

        let text = self.render_toml();
        let mut entry: GameEntry = toml::from_str(&text)
            .map_err(|err| vec![format!("渲染出的 card.toml 无法解析：{err}")])?;
        entry.id = id.to_string();
        Ok(entry)
    }

    /// 表单 → `card.toml` 文本。
    ///
    /// 字段顺序固定（身份 → 基础信息 → 枚举 → 文本 → 资源），空字段整体省略；
    /// 字符串用 [`quote`] 转义、列表写成内联数组，保持手改也舒服的格式。
    pub fn render_toml(&self) -> String {
        let mut out = String::new();
        out.push_str("# 游戏卡片。字段与写法见 games/README.md 与 games/写作指南.md。\n");
        out.push_str("# 由 tools/gamecard-editor 保存（也可以手改；改完跑 cargo test 校验）。\n");

        push_string(&mut out, "name", &self.name);
        push_string(&mut out, "name_en", &self.name_en);
        push_string(&mut out, "platform", &self.platform);
        if let Ok(year) = self.year.trim().parse::<u32>() {
            out.push_str(&format!("year = {year}\n"));
        }
        push_array(
            &mut out,
            "mechanism_tags",
            &split_list(&self.mechanism_tags),
        );
        let roles: Vec<String> = self
            .role_fit
            .iter()
            .map(|role| role.trim().to_string())
            .filter(|role| !role.is_empty())
            .collect();
        push_array(&mut out, "role_fit", &roles);
        push_string(&mut out, "priority", &self.priority);
        push_string(&mut out, "play_status", &self.play_status);
        push_string(&mut out, "hours_band", &self.hours_band);
        push_string(&mut out, "completion", &self.completion);
        push_string(&mut out, "difficulty_mode", &self.difficulty_mode);
        if let Ok(score) = self.score.trim().parse::<f64>() {
            out.push_str(&format!("score = {score}\n"));
        }
        push_string(&mut out, "one_line_observation", &self.one_line_observation);
        push_string(&mut out, "limitation", &self.limitation);
        push_string(&mut out, "honesty_note", &self.honesty_note);
        push_array(
            &mut out,
            "evidence_links",
            &split_lines(&self.evidence_links),
        );
        push_array(
            &mut out,
            "interview_points",
            &split_lines(&self.interview_points),
        );
        if self.has_breakdown {
            out.push_str("has_breakdown = true\n");
        }
        push_string(&mut out, "notes", &self.notes);
        if self.cover_only {
            out.push_str("cover_only = true\n");
        }
        push_string(&mut out, "cover", &self.cover);
        out
    }
}

/// 保存成功后的建议性提醒（不阻断保存；与站点构建脚本里的告警同源）。
pub fn warnings(entry: &GameEntry) -> Vec<String> {
    let mut warnings = Vec::new();
    let notes_empty = entry.notes.trim().is_empty();
    if entry.priority == Priority::Main && !entry.has_breakdown {
        warnings.push("priority = 主拆解，但没有拆解页：请把 has_breakdown 打开。".to_string());
    }
    if entry.has_breakdown && notes_empty {
        warnings.push("开了拆解页（has_breakdown），但 notes 为空：拆解页会没有正文。".to_string());
    }
    if !entry.has_breakdown && !notes_empty {
        warnings.push("写了 notes 但没开拆解页（has_breakdown）：这段长文不会显示。".to_string());
    }
    if entry.has_breakdown && entry.is_cover_only() {
        warnings.push("覆盖项不显示「拆解 →」按钮，has_breakdown 会被忽略。".to_string());
    }
    if !entry.is_cover_only() && entry.one_line_observation.trim().is_empty() {
        warnings
            .push("可展开卡片没有 one_line_observation：折叠态会少掉最关键的观察。".to_string());
    }
    if entry.mechanism_tags.is_empty() {
        warnings.push("mechanism_tags 为空：没有机制标签的卡片在筛选栏里很难被找到。".to_string());
    }
    if entry.role_fit.is_empty() {
        warnings.push("role_fit 为空：不填岗位方向就不能按岗位筛选。".to_string());
    }
    if entry.play_status.is_none() {
        warnings
            .push("play_status 为空：建议写清玩到哪一步（已通关 / 浅尝 / 进行中…）。".to_string());
    }
    warnings
}

/// 把一段文本拆成列表：顿号 / 逗号 / 分号 / 换行都算分隔符，去空白并保序去重。
fn split_list(text: &str) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    for raw in text.split(|ch: char| LIST_SEPARATORS.contains(&ch) || ch == '\n' || ch == '\r') {
        let item = raw.trim();
        if !item.is_empty() && !items.iter().any(|existing| existing == item) {
            items.push(item.to_string());
        }
    }
    items
}

/// 每行一条的列表（证据链接、面试可讲点）：只按行拆，行内的逗号保留原样。
fn split_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

/// 写一个字符串字段；值为空则整行省略。含换行的值会写成 TOML 多行基本字符串。
fn push_string(out: &mut String, key: &str, value: &str) {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return;
    }
    out.push_str(&format!("{key} = {}\n", quote(trimmed)));
}

/// 写一个字符串数组字段（内联数组）；空数组整行省略。
fn push_array(out: &mut String, key: &str, values: &[String]) {
    if values.is_empty() {
        return;
    }
    let items: Vec<String> = values.iter().map(|value| quote(value)).collect();
    out.push_str(&format!("{key} = [{}]\n", items.join(", ")));
}

/// 把字符串写成 TOML 值：单行用 basic string，含换行的长文本（Markdown）用多行基本字符串。
///
/// 单行时直接借 `serde_json` 的转义（JSON 字符串字面量是 TOML basic string 的子集）；
/// 多行时 `"""…"""` 让手改长篇 Markdown 时能看清结构，`\` 与 `"` 仍要转义（顺带也就把正文里
/// 出现的 `"""` 变成了安全写法）。
fn quote(value: &str) -> String {
    let normalized = value.replace("\r\n", "\n");
    if !normalized.contains('\n') {
        return serde_json::to_string(&normalized).unwrap_or_else(|_| "\"\"".to_string());
    }
    // 开头的换行符会被 TOML 忽略，正好让内容从下一行开始
    let escaped = normalized.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"\"\"\n{escaped}\"\"\"")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{HoursBand, HoursBandValue};

    /// 构造一份「该填的都填了」的表单，供各用例复用。
    fn full_form() -> CardForm {
        CardForm {
            name: "群星".to_string(),
            name_en: "Stellaris".to_string(),
            platform: "PC".to_string(),
            year: "2016".to_string(),
            mechanism_tags: "复杂系统耦合、资源循环\n复杂系统耦合".to_string(),
            role_fit: vec!["系统/数值/技术策划".to_string()],
            priority: "主拆解".to_string(),
            play_status: "进行中".to_string(),
            hours_band: "500h+（估）".to_string(),
            completion: "主线通关".to_string(),
            difficulty_mode: "普通".to_string(),
            score: "10".to_string(),
            one_line_observation: "经济与危机互相牵制。".to_string(),
            limitation: "后期操作密度高".to_string(),
            honesty_note: "仅玩 mod 未制作".to_string(),
            evidence_links: "成就截图|img/a.png\nhttps://example.com/x".to_string(),
            interview_points: "系统耦合\n数值膨胀\n事件节奏".to_string(),
            has_breakdown: true,
            notes: "## 长文\n\n- 一".to_string(),
            cover_only: false,
            cover: "cover.jpg".to_string(),
        }
    }

    /// 表单 → TOML → 解析回来的往返：列表按分隔符拆开并去重，枚举与数字都还原。
    #[test]
    fn test_form_should_round_trip_through_toml() {
        let entry = full_form().to_entry("stellaris").expect("应通过校验");

        assert_eq!(entry.name, "群星");
        assert_eq!(entry.mechanism_tags, vec!["复杂系统耦合", "资源循环"]);
        assert_eq!(entry.role_fit, vec![RoleFit::System]);
        assert_eq!(entry.priority, Priority::Main);
        assert_eq!(entry.play_status, Some(PlayStatus::Ongoing));
        assert_eq!(
            entry.hours_band,
            Some(HoursBandValue {
                band: HoursBand::Over500,
                estimated: true,
            })
        );
        assert_eq!(entry.year, Some(2016));
        assert_eq!(entry.score, Some(10.0));
        assert_eq!(entry.evidence_links.len(), 2);
        assert_eq!(
            entry.interview_points,
            vec!["系统耦合", "数值膨胀", "事件节奏"]
        );

        // 再把卡片转回表单：字段应逐项相同（「打开 → 保存」不能悄悄丢东西）
        let back = CardForm::from_entry(&entry);
        assert_eq!(back.mechanism_tags, "复杂系统耦合、资源循环");
        assert_eq!(back.hours_band, "500h+（估）");
        assert_eq!(back.year, "2016");
        assert_eq!(back.score, "10");
        assert_eq!(back.notes, "## 长文\n\n- 一");
    }

    /// 最小卡片：只填 name，其余留空也能存（对应保守迁移过来的卡片）。
    #[test]
    fn test_form_should_allow_minimal_card() {
        let form = CardForm {
            name: "只有名字".to_string(),
            ..CardForm::default()
        };
        let entry = form.to_entry("only-name").expect("最小卡片应可保存");
        assert_eq!(entry.name, "只有名字");
        assert_eq!(entry.priority, Priority::Cover, "未写优先级默认覆盖列表");
        assert!(entry.role_fit.is_empty());

        // 没有内容的字段不该被写进文件
        let text = form.render_toml();
        assert!(!text.contains("mechanism_tags"));
        assert!(!text.contains("cover ="));
    }

    /// 校验错误要一次列全：缺 name、数字非数字、枚举非法、时长档非法。
    #[test]
    fn test_form_should_report_all_errors_at_once() {
        let form = CardForm {
            name: "  ".to_string(),
            year: "很久以前".to_string(),
            score: "满分".to_string(),
            priority: "很重要".to_string(),
            play_status: "玩过".to_string(),
            hours_band: "100h".to_string(),
            role_fit: vec!["美术".to_string()],
            ..CardForm::default()
        };
        let errors = form.to_entry("bad").expect_err("应报错");
        assert_eq!(errors.len(), 7, "七处错误应一次列全：{errors:?}");
        for keyword in [
            "name",
            "year",
            "score",
            "priority",
            "play_status",
            "hours_band",
            "role_fit",
        ] {
            assert!(
                errors.iter().any(|err| err.contains(keyword)),
                "缺少对 {keyword} 的报错：{errors:?}"
            );
        }
    }

    /// 提醒：主拆解却没开拆解页、缺观察 / 机制标签 / 岗位 / 状态都要提示（不阻断保存）。
    #[test]
    fn test_warnings_should_flag_missing_required_fields() {
        let form = CardForm {
            name: "主拆解但没拆解页".to_string(),
            priority: "主拆解".to_string(),
            ..CardForm::default()
        };
        let entry = form.to_entry("main-nodoc").expect("应通过校验");
        let warnings = warnings(&entry);
        for keyword in [
            "has_breakdown",
            "one_line_observation",
            "mechanism_tags",
            "role_fit",
            "play_status",
        ] {
            assert!(
                warnings.iter().any(|text| text.contains(keyword)),
                "缺少对 {keyword} 的提醒：{warnings:?}"
            );
        }
    }

    /// 拆解页开关与 `notes` 的搭配提醒：开了没正文 / 有正文没开 / 覆盖项忽略开关。
    #[test]
    fn test_warnings_should_flag_breakdown_switch_mismatch() {
        // 开了拆解页但没有 notes
        let empty_notes = CardForm {
            name: "开了拆解页没正文".to_string(),
            has_breakdown: true,
            ..CardForm::default()
        };
        let entry = empty_notes.to_entry("bd-empty").expect("应通过校验");
        assert!(
            warnings(&entry)
                .iter()
                .any(|text| text.contains("notes 为空")),
            "应提醒拆解页没有正文：{:?}",
            warnings(&entry)
        );

        // 写了 notes 却没开开关
        let notes_only = CardForm {
            name: "有长文没开拆解页".to_string(),
            notes: "## 长文".to_string(),
            ..CardForm::default()
        };
        let entry = notes_only.to_entry("bd-off").expect("应通过校验");
        assert!(
            warnings(&entry)
                .iter()
                .any(|text| text.contains("没开拆解页")),
            "应提醒长文不会显示：{:?}",
            warnings(&entry)
        );

        // 覆盖项开了开关 → 会被忽略
        let cover_with_switch = CardForm {
            name: "覆盖项开拆解页".to_string(),
            has_breakdown: true,
            notes: "## 长文".to_string(),
            cover_only: true,
            ..CardForm::default()
        };
        let entry = cover_with_switch.to_entry("bd-cover").expect("应通过校验");
        assert!(
            warnings(&entry)
                .iter()
                .any(|text| text.contains("覆盖项不显示")),
            "应提醒覆盖项忽略开关：{:?}",
            warnings(&entry)
        );
    }

    /// 带引号、反斜杠、换行的文本要能安全往返（TOML 转义不能漏）。
    #[test]
    fn test_form_should_escape_special_characters() {
        let form = CardForm {
            name: "带\"引号\"的名字".to_string(),
            one_line_observation: "第一行\n第二行 \\ 反斜杠".to_string(),
            ..CardForm::default()
        };
        let entry = form.to_entry("escape").expect("应通过校验");
        assert_eq!(entry.name, "带\"引号\"的名字");
        assert_eq!(entry.one_line_observation, "第一行\n第二行 \\ 反斜杠");
    }

    /// 含换行的长文本（Markdown）写成 TOML 多行基本字符串，读回来与表单逐字相同。
    #[test]
    fn test_form_should_write_multiline_toml_for_long_text() {
        let notes = "## 系统耦合\n\n- 第一条\n- 第二条\n\n代码 `a\\b` 与引号 \"q\"";
        let form = CardForm {
            name: "长文卡片".to_string(),
            notes: notes.to_string(),
            ..CardForm::default()
        };

        let text = form.render_toml();
        assert!(
            text.contains("notes = \"\"\"\n## 系统耦合"),
            "长文本应写成多行基本字符串：{text}"
        );

        let entry = form.to_entry("long-text").expect("应通过校验");
        assert_eq!(entry.notes, notes);
        // 再转回表单，字段不能丢（编辑器「打开 → 保存」要幂等）
        assert_eq!(CardForm::from_entry(&entry).notes, notes);
    }
}
