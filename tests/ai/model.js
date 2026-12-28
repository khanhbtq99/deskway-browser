// Máy chủ AI giả: nói được cả ba kiểu API, kiểm yêu cầu có đúng kiểu không, trả lời theo kịch bản của bài thử.
'use strict';
class Fake {
  constructor() { this.script = []; this.bodies = []; this.errors = []; this.keys = []; this.delay = 0; }
  // Mỗi bước: (ctx) => {text, calls:[{name,args}]}; ctx.last là kết quả công cụ gần nhất, ctx.ref('chữ') tìm mã phần tử.
  play(steps) { this.script = steps.slice(); this.bodies = []; this.keys = []; }
  need(ok, msg) { if (!ok) this.errors.push(msg); }
  handle(req, res) {
    let raw = '';
    req.on('data', d => { raw += d; });
    req.on('end', async () => {
      if (req.url.startsWith('/chuyen')) { res.writeHead(302, { location: 'http://evil.test/khoa' }); res.end(); return; }
      if (req.url.startsWith('/loi')) { res.writeHead(401, { 'content-type': 'application/json' }); res.end(JSON.stringify({ error: { message: 'Incorrect API key provided: ' + (req.headers.authorization || '').slice(7) } })); return; }
      if (req.method === 'GET') { res.writeHead(200, { 'content-type': 'application/json' }); res.end(JSON.stringify({ data: [{ id: 'gia-2' }, { id: 'gia-1' }] })); return; }
      const b = JSON.parse(raw);
      this.bodies.push(raw);
      const kind = req.url.includes('/v1/messages') ? 'anthropic' : req.url.includes(':generateContent') ? 'gemini' : 'openai';
      this.keys.push(req.headers.authorization || req.headers['x-api-key'] || req.headers['x-goog-api-key'] || '');
      const last = this[kind](b, req);
      const step = this.script.shift() || (() => ({ text: 'Xong.' }));
      const ctx = { last, ref: t => { const m = [...last.matchAll(/\[(e\d+)\] ([^\n]*)/g)].find(x => x[2].includes(t)); if (!m) this.errors.push(`không thấy "${t}" trong:\n${last}`); return m ? m[1] : 'e0'; } };
      let out; try { out = step(ctx); } catch (e) { this.errors.push(String(e)); out = { text: 'lỗi' }; }
      if (this.delay) await new Promise(r => setTimeout(r, this.delay));
      res.writeHead(200, { 'content-type': 'application/json' });
      res.end(JSON.stringify(this['say_' + kind](out)));
    });
  }
  openai(b, req) {
    this.need(req.url === '/v1/chat/completions', 'đường dẫn openai: ' + req.url);
    this.need(b.model === 'gia-1' && b.stream === false && b.tools.every(t => t.type === 'function' && t.function.parameters.type === 'object'), 'thân openai');
    let open = [];
    for (const m of b.messages) {
      if (m.role === 'assistant') { this.need(!open.length, 'lời gọi chưa có kết quả'); open = (m.tool_calls || []).map(t => t.id); }
      else if (m.role === 'tool') { this.need(open.includes(m.tool_call_id), 'kết quả lạc'); open = open.filter(x => x !== m.tool_call_id); }
      else this.need(!open.length, 'thiếu kết quả trước lời người dùng');
    }
    const l = b.messages[b.messages.length - 1]; return String(l.content);
  }
  say_openai(o) { return { choices: [{ finish_reason: o.calls ? 'tool_calls' : 'stop', message: { role: 'assistant', content: o.text || null, ...(o.calls ? { tool_calls: o.calls.map((c, i) => ({ id: 'c' + Math.random().toString(36).slice(2) + i, type: 'function', function: { name: c.name, arguments: c.raw || JSON.stringify(c.args || {}) } })) } : {}) } }], usage: { total_tokens: o.tokens || 1000 } }; }
  anthropic(b, req) {
    this.need(req.headers['anthropic-version'] === '2026-10-21' && b.max_tokens > 0 && b.model === 'gia-1' && !('temperature' in b), 'thân anthropic');
    this.need(b.tools.every(t => t.input_schema && t.input_schema.type === 'object'), 'công cụ anthropic');
    b.messages.forEach((m, i) => {
      if (m.role !== 'assistant') return;
      const ids = m.content.filter(c => c.type === 'tool_use').map(c => c.id), n = b.messages[i + 1];
      this.need(m.content[0].type === 'thinking' && m.content[0].signature === 'ky', 'mất khối suy nghĩ');
      if (ids.length) this.need(n && n.role === 'user' && ids.every(id => n.content.some(c => c.type === 'tool_result' && c.tool_use_id === id)), 'thiếu tool_result');
    });
    const l = b.messages[b.messages.length - 1]; return l.content.map(c => c.text || c.content || '').join('\n');
  }
  say_anthropic(o) { return { type: 'message', role: 'assistant', stop_reason: o.calls ? 'tool_use' : 'end_turn', content: [{ type: 'thinking', thinking: '', signature: 'ky' }, ...(o.text ? [{ type: 'text', text: o.text }] : []), ...(o.calls || []).map((c, i) => ({ type: 'tool_use', id: 'toolu_' + Math.random().toString(36).slice(2) + i, name: c.name, input: c.args || {} }))], usage: { input_tokens: 700, output_tokens: 300 } }; }
  gemini(b, req) {
    this.need(req.url === '/v1beta/models/gia-1:generateContent', 'đường dẫn gemini: ' + req.url);
    this.need(b.systemInstruction && b.tools[0].functionDeclarations.length >= 9 && !('model' in b), 'thân gemini');
    b.contents.forEach((c, i) => { const f = c.parts.filter(p => p.functionCall); if (f.length) { this.need(f[0].thoughtSignature === 'ky', 'mất chữ ký'); const n = b.contents[i + 1]; this.need(n && n.parts.filter(p => p.functionResponse).length === f.length, 'thiếu functionResponse'); } });
    const l = b.contents[b.contents.length - 1]; return l.parts.map(p => p.text || (p.functionResponse && (p.functionResponse.response.result || p.functionResponse.response.error)) || '').join('\n');
  }
  say_gemini(o) { return { candidates: [{ finishReason: 'STOP', content: { role: 'model', parts: [...(o.text ? [{ text: o.text }] : []), ...(o.calls || []).map(c => ({ functionCall: { name: c.name, args: c.args || {} }, thoughtSignature: 'ky' }))] } }], usageMetadata: { totalTokenCount: 1000 } }; }
}
module.exports = { Fake };
