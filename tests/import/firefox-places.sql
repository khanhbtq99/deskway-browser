CREATE TABLE moz_places(id INTEGER PRIMARY KEY, url TEXT, title TEXT, visit_count INTEGER, last_visit_date INTEGER);
CREATE TABLE moz_bookmarks(id INTEGER PRIMARY KEY, type INTEGER, fk INTEGER, parent INTEGER, title TEXT);
INSERT INTO moz_places VALUES
  (1,'https://read.example.test/','Đọc sách',7,1700000002000000),
  (2,'https://new.example.test/','Trang mới',7,1700000003000000),
  (3,'https://unused.example.test/','Chưa ghé',0,NULL),
  (4,'about:config','Nội bộ',99,1700000004000000);
INSERT INTO moz_bookmarks VALUES
  (10,2,NULL,NULL,'Thư mục học'),
  (11,1,1,10,NULL),
  (12,1,3,10,'Đọc sau'),
  (13,1,4,10,'Không nhập');
