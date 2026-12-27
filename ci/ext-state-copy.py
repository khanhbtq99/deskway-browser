# Tạo bản sao hồ sơ Chromium với trạng thái tiện ích đổi theo yêu cầu, để thử thanh tiện ích của Deskway.
# python ext-state-copy.py <Default gốc> <thư mục sao> <id> <tat|bat-ghim|bat-khong-ghim>
import json, shutil, sys, os
src, dst, ext, case = sys.argv[1:5]
shutil.rmtree(dst, ignore_errors=True)
shutil.copytree(os.path.join(src, "Extensions"), os.path.join(dst, "Extensions"))
for f in ("Secure Preferences", "Preferences"):
    p = os.path.join(src, f)
    if not os.path.exists(p):
        continue
    j = json.load(open(p, encoding="utf-8-sig"))
    ex = j.setdefault("extensions", {})
    st = ex.get("settings", {}).get(ext)
    if st is not None:
        if case == "tat":
            st["disable_reasons"] = [1]
        else:
            st.pop("disable_reasons", None)
            st.pop("state", None)
    if f == "Preferences":
        ex["pinned_extensions"] = [ext] if case == "bat-ghim" else []
    json.dump(j, open(os.path.join(dst, f), "w", encoding="utf-8"))
print("ok", case)
