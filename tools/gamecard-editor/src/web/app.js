// 游戏卡片编辑器前端：拉列表 → 填表单 → 实时预览（走 /api/games 系列接口）。
// 卡片 HTML 与折叠样式都由服务端复用站点模板渲染，这里只负责取值与回填。

/** Markdown 字段的提示文案（`prose: true` 的字段都会显示它）。 */
const PROSE_HINT = '支持 Markdown：**粗体**、`- 列表`、> 引用、![说明](文件名)；图片点「插入图片」上传';

/** 表单字段定义：key 对应 CardForm 的字段名，source 指向后端给的枚举选项；`prose: true` 表示该字段按 Markdown 写。 */
const FIELDS = [
  { key: 'name', label: '中文名（必填）', type: 'text' },
  { key: 'name_en', label: '英文名 / 系列名', type: 'text' },
  { key: 'platform', label: '平台', type: 'text', placeholder: 'PC / Nintendo Switch' },
  { key: 'year', label: '年份', type: 'text', placeholder: '2016' },
  { key: 'priority', label: '优先级（主拆解 排最前，覆盖列表 最弱）', type: 'select', source: 'priority' },
  { key: 'play_status', label: '游玩状态', type: 'select', source: 'play_status' },
  { key: 'hours_band', label: '游玩时长档（可带「（估）」）', type: 'text', placeholder: '20–100h（估）' },
  { key: 'completion', label: '完成度', type: 'text', placeholder: '主线通关、全要素' },
  { key: 'difficulty_mode', label: '难度模式', type: 'text', placeholder: '普通 / 最高难度 / 攻略配置' },
  { key: 'score', label: '评分（弱化显示，不参与排序）', type: 'text', placeholder: '10' },
  { key: 'mechanism_tags', label: '机制标签（用「、」或换行分隔）', type: 'textarea', rows: 2 },
  { key: 'role_fit', label: '岗位方向', type: 'checks', source: 'role_fit' },
  { key: 'one_line_observation', label: '一句话观察（折叠态只显示 2 行，展开态全文）', type: 'textarea', rows: 3, prose: true },
  { key: 'limitation', label: '限制 / 代价', type: 'textarea', rows: 3, prose: true },
  { key: 'honesty_note', label: '诚实边界（有前提条件时必须写）', type: 'textarea', rows: 3, prose: true },
  { key: 'evidence_links', label: '证据链接（每行一条：标签|地址）', type: 'textarea', rows: 2 },
  { key: 'interview_points', label: '面试可讲点（每行一条，建议 3 条）', type: 'textarea', rows: 4, prose: true },
  { key: 'has_breakdown', label: '有拆解页（生成 /games/<id>/ 并显示「拆解 →」按钮）', type: 'checkbox' },
  { key: 'notes', label: '拆解长文（只在拆解页显示，按 Markdown 写）', type: 'textarea', rows: 8, prose: true },
  { key: 'cover_only', label: '覆盖项（弱化样式、不展开）', type: 'checkbox' },
  { key: 'cover', label: '封面文件名（相对游戏目录）', type: 'text', placeholder: 'cover.jpg' },
];

/** 预览刷新防抖（毫秒）：避免每敲一个字就打一次接口。 */
const PREVIEW_DEBOUNCE_MS = 300;

const state = { games: [], currentId: null, timer: null, pendingImageField: null };

/** 统一的 JSON 请求：失败时抛出可展示的错误文字。 */
async function requestJson(url, init) {
  const response = await fetch(url, init);
  try {
    return await response.json();
  } catch (error) {
    throw new Error(`服务端返回的不是 JSON（HTTP ${response.status}）`);
  }
}

/** 生成表单骨架：按字段定义创建控件，值在 writeForm 里填。 */
function buildForm() {
  const host = document.getElementById('form-fields');
  host.innerHTML = '';
  for (const field of FIELDS) {
    const row = document.createElement('label');
    row.className = 'ed-row';

    const head = document.createElement('span');
    head.className = 'ed-row-head';
    const title = document.createElement('span');
    title.className = 'ed-label';
    title.textContent = field.label;
    head.appendChild(title);
    if (field.prose) {
      // Markdown 字段：右侧一个「插入图片」按钮（上传后在光标处插 `![说明](文件名)`）
      const insert = document.createElement('button');
      insert.type = 'button';
      insert.className = 'ed-insert';
      insert.dataset.insertFor = field.key;
      insert.textContent = '＋ 插入图片';
      head.appendChild(insert);
    }
    row.appendChild(head);

    if (field.prose) {
      const hint = document.createElement('span');
      hint.className = 'ed-hint';
      hint.textContent = PROSE_HINT;
      row.appendChild(hint);
    }

    let input;
    if (field.type === 'textarea') {
      input = document.createElement('textarea');
      input.rows = field.rows ?? 2;
    } else if (field.type === 'select') {
      input = document.createElement('select');
    } else if (field.type === 'checks') {
      input = document.createElement('div');
      input.className = 'ed-checks';
    } else if (field.type === 'checkbox') {
      input = document.createElement('input');
      input.type = 'checkbox';
    } else {
      input = document.createElement('input');
      input.type = 'text';
    }
    if (field.placeholder) input.placeholder = field.placeholder;
    input.dataset.field = field.key;
    if (field.type === 'checkbox') {
      // 复选框跟标题同一行：另起一行会看不出它在给哪个字段打勾
      head.classList.add('ed-row-head-inline');
      head.appendChild(input);
    } else {
      row.appendChild(input);
    }
    host.appendChild(row);
  }
}

/** 用后端返回的枚举选项填下拉框与多选框。 */
function fillOptions(options) {
  for (const field of FIELDS) {
    const node = document.querySelector(`[data-field="${field.key}"]`);
    if (!node) continue;
    if (field.type === 'select') {
      node.innerHTML = '';
      const empty = document.createElement('option');
      empty.value = '';
      empty.textContent = '（不填）';
      node.appendChild(empty);
      for (const value of options[field.source] ?? []) {
        const option = document.createElement('option');
        option.value = value;
        option.textContent = value;
        node.appendChild(option);
      }
    } else if (field.type === 'checks') {
      node.innerHTML = '';
      for (const value of options[field.source] ?? []) {
        const label = document.createElement('label');
        label.className = 'ed-check';
        const box = document.createElement('input');
        box.type = 'checkbox';
        box.value = value;
        const text = document.createElement('span');
        text.textContent = value;
        label.appendChild(box);
        label.appendChild(text);
        node.appendChild(label);
      }
    }
  }
}

/** 读表单 → CardForm 形状的对象（键名与后端字段一致）。 */
function readForm() {
  const form = {};
  for (const field of FIELDS) {
    const node = document.querySelector(`[data-field="${field.key}"]`);
    if (!node) continue;
    if (field.type === 'checks') {
      form[field.key] = Array.from(node.querySelectorAll('input:checked')).map((box) => box.value);
    } else if (field.type === 'checkbox') {
      form[field.key] = node.checked;
    } else {
      form[field.key] = node.value;
    }
  }
  return form;
}

/** 用后端返回的字段值回填表单。 */
function writeForm(values) {
  for (const field of FIELDS) {
    const node = document.querySelector(`[data-field="${field.key}"]`);
    if (!node) continue;
    const fallback = field.type === 'checks' ? [] : field.type === 'checkbox' ? false : '';
    const value = values[field.key] ?? fallback;
    if (field.type === 'checks') {
      for (const box of node.querySelectorAll('input[type="checkbox"]')) {
        box.checked = Array.isArray(value) && value.includes(box.value);
      }
    } else if (field.type === 'checkbox') {
      node.checked = Boolean(value);
    } else {
      node.value = value;
    }
  }
}

/** 渲染校验错误 / 提醒消息。 */
function renderMessages(messages) {
  const host = document.getElementById('messages');
  host.innerHTML = '';
  for (const item of messages ?? []) {
    const li = document.createElement('li');
    li.className = `ed-message ed-message-${item.level}`;
    li.textContent = `${item.level === 'error' ? '错误' : '提醒'}：${item.text}`;
    host.appendChild(li);
  }
}

/** 把服务端渲染好的卡片 HTML 塞进预览区（与线上同一份模板）。 */
function renderPreview(html) {
  document.getElementById('preview').innerHTML = html ?? '';
}

/** 预览里的封面 URL 是 /games/<id>/cover.jpg：加时间戳绕过浏览器缓存。 */
function reloadPreviewImages() {
  for (const image of document.querySelectorAll('#preview img')) {
    const url = new URL(image.src, window.location.href);
    url.searchParams.set('t', String(Date.now()));
    image.src = url.toString();
  }
}

function showStatus(text) {
  document.getElementById('status').textContent = text;
}

/** 把接口返回的整包数据落到界面上。 */
function applyPayload(payload) {
  if (payload.options) fillOptions(payload.options);
  if (payload.form) writeForm(payload.form);
  renderPreview(payload.preview_html);
  renderMessages(payload.messages);
}

/** 拉列表并刷新左栏。 */
async function loadList() {
  const payload = await requestJson('/api/games');
  state.games = payload.games ?? [];
  renderList();
}

/** 渲染左栏（按搜索框过滤）。 */
function renderList() {
  const keyword = document.getElementById('search').value.trim().toLowerCase();
  const host = document.getElementById('game-list');
  host.innerHTML = '';
  for (const game of state.games) {
    if (keyword && !`${game.name} ${game.id}`.toLowerCase().includes(keyword)) continue;
    const li = document.createElement('li');
    const button = document.createElement('button');
    button.type = 'button';
    button.className = `ed-item${game.id === state.currentId ? ' ed-item-active' : ''}`;
    button.textContent = game.name;
    button.title = game.id;
    button.addEventListener('click', () => selectGame(game.id));
    li.appendChild(button);
    host.appendChild(li);
  }
}

/** 选中一张卡片：读接口、回填表单、显示预览。 */
async function selectGame(id) {
  state.currentId = id;
  renderList();
  const payload = await requestJson(`/api/games/${encodeURIComponent(id)}`);
  if (!payload.ok) {
    renderMessages(payload.messages);
    showStatus(`读取 ${id} 失败`);
    return;
  }
  applyPayload(payload);
  showStatus(`正在编辑 ${id}`);
}

/** 实时预览：dry_run 只校验 + 渲染，不写盘。 */
async function previewOnce() {
  if (!state.currentId) return;
  try {
    const payload = await requestJson(`/api/games/${encodeURIComponent(state.currentId)}`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ form: readForm(), dry_run: true }),
    });
    // 选项是固定枚举（只在切卡片 / 保存时重建），这里不重建，否则会把用户刚选的值清空
    if (payload.preview_html) renderPreview(payload.preview_html);
    renderMessages(payload.messages);
  } catch (error) {
    showStatus(`预览失败：${error.message}`);
  }
}

/** 输入防抖：停止输入 300 ms 后才打预览接口。 */
function schedulePreview() {
  window.clearTimeout(state.timer);
  state.timer = window.setTimeout(previewOnce, PREVIEW_DEBOUNCE_MS);
}

/** 保存：写回 card.toml；失败时把错误一次列全。 */
async function save() {
  if (!state.currentId) return;
  showStatus('保存中…');
  const payload = await requestJson(`/api/games/${encodeURIComponent(state.currentId)}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ form: readForm(), dry_run: false }),
  });
  if (!payload.ok) {
    renderMessages(payload.messages);
    showStatus('保存失败：先修上面的错误');
    return;
  }
  applyPayload(payload);
  showStatus(`已保存 ${payload.id}`);
  // 名字可能改了 → 刷新左栏（不重新选中，避免覆盖表单）
  await loadList();
}

/** 上传封面：先保存当前表单（上传会重写 card.toml），再上传并刷新预览。 */
async function uploadCover(file) {
  if (!state.currentId) return;
  await save();
  if (document.getElementById('messages').querySelector('.ed-message-error')) return;
  showStatus('上传封面…');
  const payload = await requestJson(`/api/games/${encodeURIComponent(state.currentId)}/cover`, {
    method: 'POST',
    headers: { 'Content-Type': file.type || 'application/octet-stream' },
    body: file,
  });
  if (!payload.ok) {
    renderMessages(payload.messages);
    showStatus('封面上传失败');
    return;
  }
  applyPayload(payload);
  reloadPreviewImages();
  showStatus('封面已更新（cover.jpg）');
}

/** 新建卡片：问 id 与中文名，成功后直接切过去编辑。 */
async function createGame() {
  const id = window.prompt('新卡片的目录名（ASCII 小写，如 stellaris）：');
  if (!id) return;
  const name = window.prompt('中文名：');
  if (!name) return;
  const payload = await requestJson('/api/games', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ id, name }),
  });
  if (!payload.ok) {
    renderMessages(payload.messages);
    return;
  }
  await loadList();
  await selectGame(payload.id);
}

/** 在文本框的光标处插入一段文本（前后补换行，避免把 Markdown 标记插进句子中间）。 */
function insertAtCursor(textarea, text) {
  const start = textarea.selectionStart ?? textarea.value.length;
  const end = textarea.selectionEnd ?? textarea.value.length;
  const before = textarea.value.slice(0, start);
  const after = textarea.value.slice(end);
  const prefix = before.length > 0 && !before.endsWith('\n') ? '\n' : '';
  const suffix = after.length > 0 && !after.startsWith('\n') ? '\n' : '';
  textarea.value = `${before}${prefix}${text}${suffix}${after}`;
  const caret = before.length + prefix.length + text.length + suffix.length;
  textarea.selectionStart = caret;
  textarea.selectionEnd = caret;
  textarea.focus();
  // 让实时预览跟着刷新
  textarea.dispatchEvent(new Event('input', { bubbles: true }));
}

/** 上传一张正文插图并插进指定文本框：`![说明](文件名)`。 */
async function insertImage(fieldKey, file) {
  if (!state.currentId) return;
  showStatus('上传插图…');
  const url = `/api/games/${encodeURIComponent(state.currentId)}/image?name=${encodeURIComponent(file.name)}`;
  const response = await fetch(url, {
    method: 'POST',
    headers: { 'Content-Type': file.type || 'application/octet-stream' },
    body: file,
  });
  const payload = await response.json().catch(() => ({ ok: false, messages: [] }));
  if (!payload.ok) {
    renderMessages(payload.messages ?? []);
    showStatus('插图上传失败');
    return;
  }
  const alt = window.prompt('图片说明（Markdown 的 alt 文字，可留空）：', '') ?? '';
  const textarea = document.querySelector(`[data-field="${fieldKey}"]`);
  if (textarea) insertAtCursor(textarea, `![${alt}](${payload.file})`);
  showStatus(`已插入 ${payload.file}（还要点「保存」才会写进 card.toml）`);
}

// ---- 启动 ----
buildForm();
document.getElementById('search').addEventListener('input', renderList);
document.getElementById('new-game').addEventListener('click', createGame);
document.getElementById('save').addEventListener('click', save);
document.getElementById('cover-file').addEventListener('change', (event) => {
  const file = event.target.files?.[0];
  if (file) uploadCover(file);
});
const form = document.getElementById('card-form');
form.addEventListener('input', schedulePreview);
form.addEventListener('change', schedulePreview);

// Markdown 字段的「插入图片」：点按钮 → 选文件 → 上传 → 插到对应文本框的光标处
const imageInput = document.getElementById('image-file');
document.getElementById('form-fields').addEventListener('click', (event) => {
  const button = event.target.closest('.ed-insert');
  if (!button) return;
  // 按钮在 <label> 里：拦住默认行为，免得被当成点击标签去聚焦文本框、把光标位置冲掉
  event.preventDefault();
  state.pendingImageField = button.dataset.insertFor;
  imageInput.value = '';
  imageInput.click();
});
imageInput.addEventListener('change', () => {
  const file = imageInput.files?.[0];
  if (file && state.pendingImageField) insertImage(state.pendingImageField, file);
});

await loadList();
if (state.games.length > 0) await selectGame(state.games[0].id);
