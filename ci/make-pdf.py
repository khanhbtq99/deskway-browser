# Tạo file PDF nhỏ nhiều trang để thử trình xem PDF (chữ ASCII, phông có sẵn trong PDF).
import sys
out = sys.argv[1]; pages = int(sys.argv[2]) if len(sys.argv) > 2 else 3
objs = []
def add(b): objs.append(b); return len(objs)
font = add(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
kids = []
pages_id = len(objs) + 1 + 2 * pages + 0  # placeholder, fixed below
page_ids = []
contents = []
for i in range(pages):
    text = f"BT /F1 36 Tf 72 700 Td (Deskway PDF test - trang {i+1}) Tj ET BT /F1 14 Tf 72 660 Td (Ctrl+F: tu khoa dw-tim-thay) Tj ET".encode()
    c = add(b"<< /Length %d >>\nstream\n" % len(text) + text + b"\nendstream")
    contents.append(c)
pages_obj_index = len(objs) + 1 + pages
for i in range(pages):
    page_ids.append(add(b"<< /Type /Page /Parent %d 0 R /MediaBox [0 0 612 792] /Contents %d 0 R /Resources << /Font << /F1 %d 0 R >> >> >>" % (pages_obj_index, contents[i], font)))
pg = add(b"<< /Type /Pages /Kids [" + b" ".join(b"%d 0 R" % p for p in page_ids) + b"] /Count %d >>" % pages)
assert pg == pages_obj_index
cat = add(b"<< /Type /Catalog /Pages %d 0 R >>" % pg)
data = bytearray(b"%PDF-1.4\n")
offs = []
for i, o in enumerate(objs, 1):
    offs.append(len(data)); data += b"%d 0 obj\n" % i + o + b"\nendobj\n"
x = len(data)
data += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objs) + 1)
for o in offs: data += b"%010d 00000 n \n" % o
data += b"trailer\n<< /Size %d /Root %d 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (len(objs) + 1, cat, x)
open(out, "wb").write(data)
