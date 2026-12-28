// Ba kiểu API: OpenAI và mọi địa chỉ tương thích (9router, Ollama, LM Studio, OpenRouter...), Anthropic, Gemini.
// Mỗi kiểu có build (lịch sử chung → yêu cầu) và parse (trả lời → chữ, lời gọi công cụ, bản gốc để gửi lại y nguyên).
// Lịch sử chỉ thêm vào cuối, không sửa phần cũ: đỡ tốn token (hãng giữ sẵn phần đầu) và đúng yêu cầu của mô hình mới.
// Khoá API không có ở đây: Deskway gắn khoá khi gửi.
'use strict';

const TOOLS = [
  { name: 'read_page', description: 'Read the current page as text. Interactive elements carry a ref like [e12]; use that ref in the other tools. Refs are only valid for the most recent reading of that page.', params: { from: { type: 'integer', description: 'Character offset to continue a long page' } }, required: [] },
  { name: 'click', description: 'Click an element by ref. Returns the page after the click.', params: { ref: { type: 'string' } }, required: ['ref'] },
  { name: 'type', description: 'Type text into a field by ref, replacing what is there. Set submit to press Enter afterwards.', params: { ref: { type: 'string' }, text: { type: 'string' }, submit: { type: 'boolean' }, append: { type: 'boolean', description: 'Add to the existing text instead of replacing it' } }, required: ['ref', 'text'] },
  { name: 'select', description: 'Choose an option in a dropdown list by its visible text.', params: { ref: { type: 'string' }, value: { type: 'string' } }, required: ['ref', 'value'] },
  { name: 'scroll', description: 'Scroll the page, or the scrollable area around ref, then read it again.', params: { direction: { type: 'string', enum: ['down', 'up', 'top', 'bottom'] }, ref: { type: 'string' } }, required: ['direction'] },
  { name: 'open_url', description: 'Open a web address. A site that is not part of this job yet needs the user\'s permission, which Deskway asks for.', params: { url: { type: 'string' }, new_tab: { type: 'boolean' } }, required: ['url'] },
  { name: 'back', description: 'Go back to the previous page.', params: {}, required: [] },
  { name: 'tabs', description: 'List the tabs that belong to this job.', params: {}, required: [] },
  { name: 'switch_tab', description: 'Switch to another tab of this job.', params: { tab: { type: 'integer' } }, required: ['tab'] },
  { name: 'wait', description: 'Wait for the page to change, then read it.', params: { seconds: { type: 'number' } }, required: [] },
];

const schema = t => ({ type: 'object', properties: t.params, required: t.required });
const parseArgs = s => { if (s && typeof s === 'object') return s; try { const v = JSON.parse(s || '{}'); return v && typeof v === 'object' && !Array.isArray(v) ? v : null; } catch (e) { return null; } };

// Lịch sử chung: {role:'user', text} | {role:'ai', raw, text, calls} | {role:'tools', results:[{id, name, text, error}]}
const PROVIDERS = {
  openai: {
    build(system, history) {
      const messages = [{ role: 'system', content: system }];
      for (const h of history) {
        if (h.role === 'user') messages.push({ role: 'user', content: h.text });
        else if (h.role === 'ai') messages.push(h.raw);
        else for (const r of h.results) messages.push({ role: 'tool', tool_call_id: r.id, content: r.text });
      }
      return { messages, tools: TOOLS.map(t => ({ type: 'function', function: { name: t.name, description: t.description, parameters: schema(t) } })) };
    },
    parse(v) {
      const c = v.choices && v.choices[0], m = c && c.message;
      if (!m) throw new Error('Máy chủ AI trả lời trống.');
      const text = typeof m.content === 'string' ? m.content : Array.isArray(m.content) ? m.content.map(p => p.text || '').join('') : '';
      const list = Array.isArray(m.tool_calls) ? m.tool_calls : [];
      // Máy chủ tương thích có khi thiếu mã lời gọi: tự đặt, và gửi lại đúng mã đó.
      list.forEach((t, i) => { if (!t.id) t.id = 'call_' + Date.now().toString(36) + i; if (!t.type) t.type = 'function'; });
      const raw = { ...m, role: 'assistant', content: m.content == null ? (list.length ? null : '') : m.content };
      delete raw.refusal; delete raw.annotations; delete raw.audio;
      if (!list.length) delete raw.tool_calls;
      return { raw, text: text || m.refusal || '', calls: list.map(t => ({ id: t.id, name: (t.function || {}).name || '', args: parseArgs((t.function || {}).arguments) })), cut: c.finish_reason === 'length' };
    },
  },
  anthropic: {
    build(system, history) {
      const messages = [];
      for (const h of history) {
        if (h.role === 'user') messages.push({ role: 'user', content: [{ type: 'text', text: h.text }] });
        else if (h.role === 'ai') messages.push({ role: 'assistant', content: h.raw });
        else messages.push({ role: 'user', content: h.results.map(r => ({ type: 'tool_result', tool_use_id: r.id, content: r.text, ...(r.error ? { is_error: true } : {}) })) });
      }
      return { max_tokens: 16000, system, messages, cache_control: { type: 'ephemeral' }, tools: TOOLS.map(t => ({ name: t.name, description: t.description, input_schema: schema(t) })) };
    },
    parse(v) {
      const c = Array.isArray(v.content) ? v.content : [];
      if (v.stop_reason === 'refusal') return { raw: null, text: 'Mô hình từ chối làm việc này.', calls: [], refused: true };
      if (!c.length) throw new Error('Máy chủ AI trả lời trống.');
      const run = v.stop_reason === 'tool_use';
      return { raw: c, text: c.filter(b => b.type === 'text').map(b => b.text).join('\n'), calls: c.filter(b => b.type === 'tool_use').map(b => ({ id: b.id, name: b.name, args: run ? parseArgs(b.input) : null })), cut: v.stop_reason === 'max_tokens' };
    },
  },
  gemini: {
    build(system, history) {
      const contents = [];
      for (const h of history) {
        if (h.role === 'user') contents.push({ role: 'user', parts: [{ text: h.text }] });
        else if (h.role === 'ai') contents.push(h.raw);
        else contents.push({ role: 'user', parts: h.results.map(r => ({ functionResponse: { name: r.name, ...(r.gid ? { id: r.gid } : {}), response: r.error ? { error: r.text } : { result: r.text } } })) });
      }
      return { systemInstruction: { parts: [{ text: system }] }, contents, tools: [{ functionDeclarations: TOOLS.map(t => (Object.keys(t.params).length ? { name: t.name, description: t.description, parameters: schema(t) } : { name: t.name, description: t.description })) }] };
    },
    parse(v) {
      const c = v.candidates && v.candidates[0], parts = (c && c.content && c.content.parts) || [];
      if (!parts.length) throw new Error(v.promptFeedback && v.promptFeedback.blockReason ? 'Gemini chặn nội dung này.' : 'Máy chủ AI trả lời trống.');
      return { raw: { role: 'model', parts }, text: parts.filter(p => p.text && !p.thought).map(p => p.text).join(''), calls: parts.filter(p => p.functionCall).map((p, i) => ({ id: 'g' + Date.now().toString(36) + i, gid: p.functionCall.id, name: p.functionCall.name, args: parseArgs(p.functionCall.args) })), cut: c.finishReason === 'MAX_TOKENS' };
    },
  },
};

if (typeof module !== 'undefined') module.exports = { PROVIDERS, TOOLS };
