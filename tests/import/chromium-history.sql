CREATE TABLE urls(id INTEGER PRIMARY KEY, url TEXT, title TEXT, visit_count INTEGER, last_visit_time INTEGER, hidden INTEGER);
INSERT INTO urls VALUES
  (1,'https://study.example.test/','Học tiếng Việt',5,11644473600000000 + 1700000000000000,0),
  (2,'https://recent.example.test/',NULL,5,11644473600000000 + 1700000001000000,0),
  (3,'https://hidden.example.test/','Đã ẩn',99,0,1),
  (4,'chrome://settings','Cài đặt',99,0,0),
  (5,'https://old.example.test/','Cũ',-3,1000000,0);
