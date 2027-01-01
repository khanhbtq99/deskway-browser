# Ảnh nền và băng của theme Liquid Glass

Mọi ảnh trong `ui/pics/` được vẽ bằng mã trong thư mục này, không lấy ảnh hay nét vẽ của ai, nên theo giấy phép của Deskway.

- `water.glsl`, `sand.glsl`, `bamboo.glsl`: mỗi file là hàm `wall(p, q)` của một fragment shader WebGL. Ghép sau `head.glsl`, vẽ một khung
  1400 x 860 ở tỉ lệ 2 (bốn mẫu mỗi điểm ảnh), `u_light` là 1 (bản sáng) hay 0 (bản tối), `u_k` là 0.066 (nước), 1.6 (cát), 1 (tre).
  Thu về 1920 x 1179 rồi nén WebP chất lượng 84. Bản `-nho` (320 x 182) dùng cho ô chọn ảnh trong Cài đặt.
- `ice.py`: gân băng ở hai đầu tab đang ngủ. Một file có nửa trái, nửa phải và bốn dáng xếp dọc, cao 36 px mỗi dáng.
