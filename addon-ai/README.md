# Gói AI của Deskway

Nằm ngoài gói chính. Người dùng bật ở `deskway://ai` thì Deskway tải `ai-addon.json`, kiểm chữ ký bằng khoá cập nhật rồi mới cài.

- `panel.*`: bảng chat. `agent.js`: vòng lặp. `providers.js`: nói chuyện với API kiểu OpenAI, Anthropic, Gemini.
- Gói này không giữ luật nào. Trang được đụng, việc phải hỏi, khoá API, giới hạn: ở `src/ai/` (Rust).
- Đóng gói: `Deskway.exe --ai-pack addon-ai <thư mục ra> <phiên bản>` với `DESKWAY_UPDATE_KEY`.
- Thử ngoài CEF: `ELECTRON=… bash tests/ai/run.sh`. Thử trong Deskway thật: `node tests/ai/deskway.js <Deskway.exe> <thư mục ra>`.

Ý đánh mã phần tử trên trang học từ [agent-browser](https://github.com/vercel-labs/agent-browser) (Apache-2.0); mã ở đây viết mới.
