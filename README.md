# Duplicate File Cleaner (Windows)

Phần mềm tìm và dọn file trùng trên Windows, viết bằng **Rust + Tauri v2**,
giao diện HTML/CSS/JavaScript thuần (chạy offline, không CDN). Thao tác
chọn file và phím tắt mô phỏng Windows File Explorer.

> **v0.5.0 (19/12/2026) — Tái cấu trúc giao diện:** phần chung gọn
> một chỗ (thêm thư mục, thư mục gần đây, hồ sơ quét, sáng/tối, ẩn/hiện
> preview); cấu hình chung (loại trừ thư mục cụ thể/thư viện/định dạng,
> dung lượng, loại file, ẩn/hệ thống, cache, số luồng, lưu/xóa hồ sơ)
> thu gọn trong **Cấu hình chung**; mỗi tab chỉ hiện nút quét + bộ lọc
> riêng của tab đó (loại/giới hạn nhạy cảm ở tab Nhạy cảm, ngưỡng
> lớn/tuổi ở Dọn đĩa, ngưỡng giống ở Ảnh gần giống, chọn A/B ở So sánh,
> chỉ file nhạy cảm ở File trùng); chức năng sâu (tự động chọn, hardlink,
> xuất đã chọn/báo cáo, lưu/mở phiên) thu gọn trong **Nâng cao**;
> Tạm dừng/Hủy chỉ hiện khi đang quét; nút xóa hiện kèm số lượng.
> Nhớ tab đang mở và trạng thái thu gọn/mở rộng giữa các lần mở app.
> Không bỏ chức năng nào, phím tắt giữ nguyên.
>
> **v0.4.1 (19/12/2026):** mọi cảnh báo/xác nhận liên quan danh sách
> file (xóa Recycle Bin/vĩnh viễn, xóa sạch nhóm, thư mục thư viện,
> dọn đĩa, ảnh giống, A/B, thay hardlink, thêm .gitignore) có nút
> **Xem danh sách (N file)** mở rộng tên + đường dẫn đầy đủ + dung
> lượng ngay trong modal (cuộn trong khung cố định, hiện tối đa 500
> mục, có nút sao chép toàn bộ đường dẫn; 1 file thì hiện luôn).
> Thêm tự động chọn **Giữ đường dẫn dài nhất** (hòa độ dài giữ file
> mới nhất, vẫn không tick file nhạy cảm). Thêm nút **Xuất đã chọn
> CSV/TXT**: xuất các file đã tick ô xóa (chưa tick thì file đang bôi
> đen) ra file `danh-sach-da-chon-YYYYMMDD-HHMM.csv/.txt`; CSV có
> UTF-8 BOM, cột đường dẫn/tên/dung lượng/ngày sửa/nhóm-trạng thái,
> file nhạy cảm chỉ ghi loại/trạng thái, không ghi giá trị thật.
>
> **v0.4.0 (18/12/2026) — Gói Trùng nâng cao:** tab **Ảnh gần giống**
> tìm ảnh tương tự bằng perceptual hash dHash (jpg/png/bmp/webp/gif,
> ngưỡng chỉnh được, hiện độ giống/kích thước, preview ảnh); nút **Thay
> bằng hardlink** thay file trùng đã tick bằng hardlink tới file giữ lại
> trong cùng ổ NTFS sau khi băm lại chứng minh giống hệt; tab **So sánh
> A/B** liệt kê file A đã có bản trùng ở B, chỉ có ở A, chỉ có ở B.
>
> **v0.3.0 (18/12/2026) — Gói Dọn đĩa:** tab **Dọn đĩa** tìm file lớn
> (ngưỡng chỉnh được), file cũ lâu không sửa (6 tháng/1 năm/2 năm), file
> 0 byte, thư mục rỗng và shortcut .lnk hỏng; lọc theo loại, dùng chung
> bảng chọn/xóa Recycle Bin có xác nhận. **Xuất CSV** (UTF-8 BOM, mở
> Excel) và **HTML** cho mọi tab; **lưu/mở phiên quét** JSON và so sánh
> tổng với phiên trước. Nút **Thu gọn cấu hình** trả chiều cao cho bảng.
>
> **v0.2.0 (18/12/2026) — Gói IT:** file nhạy cảm được kiểm tra trạng
> thái Git (đang bị theo dõi / đã được .gitignore che / chưa theo dõi,
> chưa che / không thuộc repo) và có nút **Thêm vào .gitignore** sau xác
> nhận; nhận diện thêm API key/token, private key, chuỗi kết nối
> database và JWT (chỉ hiện số lượng + gợi ý đã che). Tab **Thư viện**
> thống kê thư mục thư viện/build ngốn đĩa theo dung lượng. **Hồ sơ quét**
> mẫu Code IT / Tài liệu / Ảnh + Video / Toàn bộ ổ, lưu hồ sơ riêng và
> nhớ thư mục gần đây.
>
> **v0.1.2 (18/12/2026):** thêm tùy chọn **Bỏ qua thư mục thư
> viện/build** (mặc định BẬT) — không quét vào `node_modules`, `.git`,
> `target`, `vendor`, `__pycache__`, `.venv`… ở bất kỳ cấp nào trong cả
> hai lượt quét, trạng thái có đếm số thư mục thư viện đã bỏ qua. Danh
> sách sửa được trong ô **Loại trừ thư mục**, có nút **Mặc định** khôi
> phục, được nhớ cho lần mở sau; tắt tùy chọn khi muốn quét toàn bộ.
> Thư mục gốc chọn trực tiếp (kể cả chính `node_modules`) vẫn được quét.
> Chi tiết danh sách ở mục "Loại trừ thư mục thư viện/build" bên dưới.
>
> **v0.1.1 (18/12/2026):** sửa lỗi giật màn hình khi quét — vùng trạng
> thái tiến độ cố định chiều cao một dòng, đường dẫn dài rút gọn ở
> giữa, số liệu có dấu phân cách nghìn, cập nhật trạng thái tối đa
> khoảng 10 lần/giây và không còn hiện tiền tố đường dẫn dài `\\?\`
> trên giao diện. Thêm ô **Loại trừ định dạng** (ví dụ `d.ts, map,
> log, tmp`): bỏ qua các định dạng đó ở cả quét file trùng và quét
> nhạy cảm ngay từ tầng duyệt file, hỗ trợ đuôi ghép như `d.ts`,
> không phân biệt hoa thường, danh sách được nhớ cho lần mở sau.

## Tính năng chính

### Quét file trùng (pipeline 5 tầng)

1. **Walk & Filter**: duyệt đệ quy thư mục đã chọn, bỏ qua thư mục loại trừ,
   `$RECYCLE.BIN`, `System Volume Information` (khi bật "bỏ qua file hệ
   thống"), symlink/junction (không follow), file ẩn (khi bật), file ngoài
   giới hạn dung lượng/đuôi file. File lỗi quyền đọc được đếm và ghi lý do mẫu.
2. **Group by Size**: gom theo dung lượng, loại ngay nhóm chỉ có 1 file.
3. **Partial Hash**: băm XXH3-128 trên 64 KB đầu + 64 KB cuối; file
   ≤ 128 KB băm toàn bộ và coi luôn là full hash.
4. **Full Hash**: file còn trùng sau partial được băm toàn bộ theo stream
   buffer 1 MB. Trước khi băm kiểm tra SQLite cache khóa
   `(path, size, mtime)`; file đổi size/mtime sẽ băm lại.
5. **Emit kết quả**: nhóm trùng được stream về giao diện ngay khi tìm thấy
   (theo từng bucket dung lượng), kèm tiến độ quét/hash và dung lượng
   tiết kiệm được.

Băm song song bằng rayon theo số luồng cấu hình (SSD nên 4–8, HDD 1–2).
**Tạm dừng** dừng thật tiến trình quét/hash, **Hủy** thoát nhanh (kiểm tra
cờ hủy trong vòng duyệt thư mục và vòng đọc chunk). Đường dẫn dài hơn
260 ký tự được xử lý bằng tiền tố `\\?\` (kể cả UNC `\\?\UNC\`) khi thao
tác I/O nội bộ, hiển thị bình thường trên giao diện.

### Loại trừ thư mục thư viện/build

Máy lập trình thường chứa hàng trăm nghìn file trong thư viện/build, quét
vào đó vừa chậm vừa nhiễu kết quả. Tùy chọn **Bỏ qua thư mục thư
viện/build** (mặc định BẬT) cắt tỉa ngay khi duyệt mọi thư mục con có tên
nằm trong danh sách **Loại trừ thư mục**, ở bất kỳ cấp nào, cho **cả quét
file trùng và quét nhạy cảm**; dòng trạng thái/tổng kết hiện "bỏ qua N thư
mục thư viện". Khớp tên không phân biệt hoa thường. Nếu thư mục gốc bạn
chọn trực tiếp trùng tên trong danh sách (ví dụ chọn thẳng
`D:\project\node_modules`) thì thư mục gốc đó vẫn được quét, chỉ thư mục
con trùng tên bên trong bị bỏ qua. Tắt tùy chọn để quét toàn bộ — nên tắt
khi quét nhạy cảm cần rà cả file cấu hình nằm trong `.gradle`/`.terraform`
hay thư mục tương tự. Danh sách sửa tự do (ngăn cách bằng dấu phẩy), nút
**Mặc định** khôi phục danh sách gốc, và cả công tắc lẫn danh sách được
nhớ cho lần mở sau.

Danh sách mặc định (40 tên, chỉ gồm thư mục thư viện/cache/build tái tạo
được; cố ý **không** gồm tên phổ thông `bin`, `obj`, `packages`, `dist`,
`build`, `out`, `coverage`, `env`, `lib`, `deps`, `tmp`, `temp`,
`release`, `debug` vì có thể chứa file thật — tự thêm nếu muốn):

- JS/TS: `node_modules`, `bower_components`, `.next`, `.nuxt`,
  `.angular`, `.svelte-kit`, `.turbo`, `.parcel-cache`, `.vite`
- Python: `__pycache__`, `.venv`, `venv`, `.tox`, `.mypy_cache`,
  `.pytest_cache`, `.ruff_cache`, `.eggs`, `site-packages`
- Rust/Java/Kotlin/Scala: `target`, `.gradle`; PHP/Go: `vendor`
- VCS/IDE/hạ tầng: `.git`, `.svn`, `.hg`, `.idea`, `.vs`, `.cache`,
  `.terraform`, `.serverless`
- iOS/Flutter: `Pods`, `DerivedData`, `.dart_tool`, `.pub-cache`
- C/C++: `cmake-build-debug`, `cmake-build-release`, `CMakeFiles`,
  `vcpkg_installed`
- Swift/Elixir/Haskell: `.build`, `_build`, `.stack-work`

### Đánh dấu file nhạy cảm (lượt quét riêng)

> Cách hiểu đã chốt: tính năng đánh dấu nhạy cảm có **công tắc mặc định
> BẬT**, nhưng lượt **"Quét file trùng" không tự đọc nội dung để tìm nhạy
> cảm kèm theo**. Chỉ khi bấm nút riêng **"Quét nhạy cảm"** chương trình
> mới kiểm tra nội dung. (Nếu anh muốn khác, sửa công tắc/nút trên giao diện.)

- Nhận diện **mật khẩu** (mẫu khóa–giá trị `password/passwd/pwd/mật khẩu/
  mat khau/mk` kèm `:` hoặc `=`, kể cả JSON; loại placeholder như `***`,
  `example`, `your_password`, `changeme`...), **email**, và **số điện thoại
  Việt Nam** (`0[3-9]` + 8 số hoặc `+84/84` + `[3-9]` + 8 số, cho phép dấu
  cách/chấm/gạch ngang; không khớp chuỗi số dài hơn). Không nhận diện
  api_key/token/secret trong nội dung ở bản này.
- Tên file nhạy cảm rõ ràng (`.env`, `credentials`, `password`, `passwd`,
  `secret`, `id_rsa`, `.pem`, `.key`) được đánh dấu theo tên kể cả khi
  không đọc nội dung. Riêng lượt quét nhạy cảm vẫn xét file ẩn có tên nhạy
  cảm (`.env`, `.env.*`) dù đang bật ẩn file ẩn — nếu không sẽ không bao
  giờ tìm thấy `.env`; thư mục ẩn vẫn bị bỏ qua, và quét trùng không có
  ngoại lệ này.
- Chỉ kiểm tra nội dung file dạng text (txt, md, csv, json, xml, ini, cfg,
  env, log, html, js, ts, py, php, java, cs, cpp, c, h, rs, go, rb, sh,
  bat, ps1, yml, yaml, toml, properties, sql... và file không đuôi nếu
  không phải binary). Giới hạn dung lượng file kiểm tra **mặc định 10 MB**,
  chỉnh được trên giao diện (gợi ý 1/5/10/25/50 MB); file vượt giới hạn và
  file binary được bỏ qua và đếm riêng. Hỗ trợ UTF-8 và UTF-16LE/BE có BOM,
  đọc stream theo dòng.
- **Không bao giờ lưu/hiển thị giá trị thật**: kết quả chỉ gồm số lượng,
  số dòng (tối đa 20 dòng/loại) và gợi ý đã che (mật khẩu `••••`, email
  `a***@example.com`, SĐT hiện 2 số đầu + 2 số cuối). Nội dung nhạy cảm
  không ghi vào SQLite cache. Preview file cũng che các dòng nhạy cảm.
- File nhạy cảm có badge cảnh báo ngay trên dòng file trùng, có tab danh
  sách nhạy cảm riêng, bộ lọc "Chỉ file nhạy cảm", và **Tự động chọn
  không bao giờ tick checkbox xóa cho file nhạy cảm** — giữ lại để người
  dùng tự quyết. Xóa thủ công file nhạy cảm có cảnh báo thêm trong hộp
  thoại xác nhận.

### File nhạy cảm và Git

Sau lượt quét nhạy cảm, chương trình tự kiểm tra trạng thái Git của từng
file tìm thấy bằng `git ls-files` / `git check-ignore` (chỉ đọc; máy
không có git thì hiện "Không kiểm tra được Git", không báo lỗi). Nhãn
hiển thị: **Đang bị Git theo dõi** (đỏ — file đã nằm trong repo/lịch sử,
cần gỡ khỏi repo và đổi mật khẩu/token), **Đã được .gitignore che**,
**Chưa theo dõi, chưa che**, **Không thuộc repo**. Với file chưa theo
dõi, panel preview có nút **Thêm vào .gitignore**: bấm sẽ hiện hộp xác
nhận nêu rõ file `.gitignore` sẽ sửa và dòng sẽ thêm; chương trình chỉ
sửa file đó, không chạy `git rm`/`commit`/`push`.

Nhận diện nhạy cảm mở rộng (bật/tắt từng loại): **API key/token**
(`api_key`, `access_token`, `auth_token`, `client_secret`, Bearer
token), **private key** (`BEGIN ... PRIVATE KEY`), **chuỗi kết nối
database** có mật khẩu (`postgres://user:pass@...`, `mongodb://...`,
`Server=...;Password=...`), **JWT**. Mọi loại chỉ hiện số lượng, số dòng
và gợi ý đã che.

### Thư viện ngốn đĩa

Nút **Quét thư viện ngốn đĩa** thống kê riêng các thư mục trong danh
sách loại trừ thư mục (node_modules, target, .venv, vendor…) trong thư
mục đã chọn: từng thư mục kèm project chứa nó, dung lượng, số file, sắp
xếp giảm dần, tổng theo loại và tổng chung. Chỉ đo dung lượng (stat),
không đọc nội dung. Chọn thư mục để mở hoặc xóa vào Recycle Bin với xác
nhận rõ dung lượng.

### Hồ sơ quét và thư mục gần đây

Hồ sơ mẫu **Code IT / Tài liệu / Ảnh + Video / Toàn bộ ổ** áp dụng nhanh
cấu hình lọc/loại trừ/nhạy cảm (giữ nguyên thư mục đã chọn). Lưu hồ sơ
riêng gồm cả thư mục quét, loại trừ định dạng/thư mục, bộ lọc và giới
hạn nhạy cảm; áp dụng/xóa hồ sơ ngay trên giao diện. Thư mục đã thêm
được nhớ trong danh sách **Thư mục gần đây** để chọn lại nhanh.

### Dọn đĩa, xuất báo cáo và phiên quét

Tab **Dọn đĩa** quét riêng (chỉ metadata, tôn trọng loại trừ thư mục
thư viện/định dạng): **file lớn** từ ngưỡng MB chỉnh được, **file cũ**
không sửa quá 6 tháng/1 năm/2 năm, **file 0 byte**, **thư mục rỗng**
(không chứa gì) và **shortcut .lnk hỏng** (đọc đích trong file .lnk,
đích không còn tồn tại; hiện đích đã mất). Một file có thể mang nhiều
nhãn (lớn + cũ). Lọc theo loại ngay trên giao diện; chọn/xóa dùng chung
bảng ảo và Recycle Bin có xác nhận, không tự xóa.

**Xuất CSV/HTML** kết quả tab hiện tại (file trùng, nhạy cảm đã che,
thư viện, dọn đĩa, ảnh gần giống, so sánh A/B) qua hộp chọn nơi lưu; CSV có BOM UTF-8 để Excel đọc
đúng tiếng Việt. **Lưu phiên** ghi toàn bộ kết quả + cấu hình ra JSON,
**Mở phiên** nạp lại để xem; sau mỗi lượt quét, dòng trạng thái so sánh
tổng số/dung lượng với phiên trước.

### Trùng nâng cao: ảnh gần giống, hardlink, so sánh A/B

**Ảnh gần giống** quét riêng các định dạng jpg/jpeg/png/bmp/webp/gif
(tôn trọng loại trừ thư mục thư viện/định dạng và lọc dung lượng), giải
mã ảnh, thu về lưới xám 9×8 và tính **dHash 64-bit**; ảnh có khoảng
cách Hamming không quá ngưỡng (mặc định 10, chỉnh 0–32) được gom một
nhóm kèm độ giống %, kích thước ảnh và preview. Ảnh gần giống **không
phải trùng hệt** (khác độ phân giải/nén/chỉnh sửa nhẹ) — tự động chọn
vẫn không tick file nhạy cảm, và hãy xem preview trước khi xóa. Giới
hạn an toàn 20.000 ảnh/lượt, báo rõ nếu chạm giới hạn.

**Thay bằng hardlink** (tab File trùng): tick ô xóa các bản muốn thay,
file không tick đầu tiên trong mỗi nhóm là file giữ lại. Sau modal xác
nhận nêu rõ số file/dung lượng tiết kiệm, chương trình băm lại toàn bộ
để chứng minh giống hệt, chỉ thay khi cùng một ổ/volume (NTFS), tạo
hardlink tạm trong thư mục đích rồi đổi tên đè lên; lỗi giữa chừng thì
xóa link tạm và file gốc nguyên vẹn. Đường dẫn vẫn còn, nhưng sửa nội
dung ở một nơi sẽ thấy ở nơi còn lại và ngày sửa/thuộc tính theo file
giữ lại.

**So sánh A/B**: chọn thư mục A và B, chương trình so theo nội dung
(dung lượng → băm một phần → băm toàn bộ, không dựa vào tên) và liệt kê
**A đã có ở B** (kèm đường dẫn bản trùng), **chỉ có ở A**, **chỉ có ở
B**; lọc theo loại, dùng chung bảng chọn/xóa Recycle Bin có xác nhận.
Xuất CSV/HTML và lưu/mở phiên quét áp dụng cả hai tab mới.

### Giao diện và thao tác giống Explorer

- Toolbar cấu hình gọn phía trên (không header cố định), bảng kết quả
  chiếm phần lớn chiều cao, panel xem trước bên phải ẩn/hiện được, thanh
  trạng thái phía dưới, dark/light mode.
- Thêm thư mục bằng dialog hoặc kéo–thả thư mục vào cửa sổ; chip thư mục
  chọn/loại trừ; lọc bỏ qua file nhỏ/lớn hơn (KB/MB/GB), loại file
  (Tất cả/Ảnh/Video/Tài liệu/Nén), ẩn/hiện file ẩn/hệ thống, dùng cache,
  số luồng.
- **Virtual list thật**: chỉ render các dòng trong viewport + overscan,
  cuộn mượt với 50.000+ dòng. Nhóm trùng màu xen kẽ, có dòng tiêu đề nhóm.
- Chọn file: click, Ctrl+click (toggle), Shift+click (range từ anchor),
  ↑/↓, Shift+↑/↓, Ctrl+A (trừ khi đang gõ trong ô nhập), Space bật/tắt
  checkbox đánh dấu xóa (checkbox độc lập với highlight chọn).
- Tự động chọn: giữ cũ nhất / giữ mới nhất / đường dẫn ngắn nhất / bỏ
  chọn tất cả (tick checkbox các bản còn lại, trừ file nhạy cảm).
- Phím tắt: Enter/double-click mở file, Delete đưa vào Recycle Bin,
  Shift+Delete xóa vĩnh viễn (hộp thoại đỏ + xác nhận), F2 đổi tên inline,
  Ctrl+C/Ctrl+X/Ctrl+V **file thật** qua clipboard Windows `CF_HDROP` +
  Preferred DropEffect (copy/cut dán thẳng ra Explorer và ngược lại; file
  bị cut hiển thị mờ, Esc hủy cut), Ctrl+Shift+C copy đường dẫn text,
  Alt+Enter mở Properties, Esc đóng menu/hủy rename/bỏ chọn. Menu chuột
  phải đầy đủ các mục trên.
- **Chống xóa sạch bản gốc**: nếu tập xóa gồm 100% file của bất kỳ nhóm
  trùng nào, hộp thoại cảnh báo rõ nhóm đó và bắt xác nhận thêm. Không
  bao giờ xóa im lặng; kết quả xóa/dán báo theo từng file.
- Dán file trùng tên tự thêm ` - Copy`, ` - Copy (2)`..., không ghi đè
  im lặng. Đổi tên kiểm tra ký tự cấm và tên reserved của Windows.

Tập file bị xóa: checkbox đánh dấu xóa nếu có, ngược lại là các file đang
highlight chọn.

### Chế độ demo khi mở bằng trình duyệt

Mở `src/index.html` ngoài Tauri (ví dụ qua server tĩnh) sẽ vào chế độ demo
dữ liệu mẫu có banner ghi rõ, dùng để xem giao diện; có nút tạo 50.000 dòng
mẫu kiểm tra virtual list. Trong Tauri luôn dùng backend thật, không lẫn
dữ liệu mẫu.

## Cấu trúc dự án

```text
duplicate-file-cleaner/
├── crates/dup-core/        # Lõi thuần Rust, KHÔNG phụ thuộc Tauri (test độc lập)
│   └── src/
│       ├── models.rs       # ScanConfig, FileItem, DuplicateGroup, Sensitive*
│       ├── pipeline.rs     # Pipeline 5 tầng, ScanControl pause/cancel
│       ├── hasher.rs       # XXH3 partial/full
│       ├── cache.rs        # SQLite cache (path, size, mtime)
│       ├── sensitive.rs    # Quét nhạy cảm riêng, che giá trị
│       ├── file_ops.rs     # Xóa/rename/paste/preview
│       └── long_path.rs    # Tiền tố \\?\ và UNC
├── src-tauri/              # Lớp Tauri v2: commands/events + Win32 clipboard
│   └── src/
│       ├── commands/       # scanner.rs, file_ops.rs, system.rs
│       ├── core/clipboard.rs  # CF_HDROP + Preferred DropEffect (cfg windows)
│       └── models/         # Re-export model từ dup-core
├── src/                    # Frontend vanilla JS, offline, không CDN
│   ├── index.html
│   ├── styles.css          # CSS tự viết (không Tailwind CDN để chạy offline)
│   └── js/                 # app.js, selection.js, shortcuts.js, virtual-list.js
├── tests/                  # Test JS bằng node --test
├── tools/make-icons.py     # Script tạo icon
└── .github/workflows/build-windows.yml  # CI build NSIS/MSI trên windows-latest
```

Điểm khác đặc tả gốc (có lý do): tách `crates/dup-core` để test lõi trên
Linux không cần WebKit của Tauri; CSS tự viết thay Tailwind CDN để chạy
offline; tên event thống nhất `scan:group_found` (đặc tả có chỗ ghi
`scan:found_group`); bổ sung command `resume_scan`, `pick_folders`,
`get_preview`, `copy_paths_text`, `open_properties`, `start_sensitive_scan`
và events `sensitive:*`, `scan:error`/`sensitive:error`.

## IPC

Commands: `start_scan`, `start_sensitive_scan`, `pause_scan`, `resume_scan`,
`cancel_scan`, `delete_files`, `clipboard_set_files`, `clipboard_paste`,
`rename_file`, `copy_paths_text`, `reveal_in_explorer`, `open_file`,
`open_properties`, `pick_folders`, `get_preview`.

Events: `scan:progress`, `scan:group_found`, `scan:finished`, `scan:error`,
`sensitive:progress`, `sensitive:found`, `sensitive:finished`,
`sensitive:error`.

## Chạy test

```bash
cargo test -p dup-core     # test lõi Rust (fixture file thật)
npm test                   # test JS: selection + virtual list 50.000 dòng
npm run check              # node --check từng file JS
```

Kết quả test cụ thể xem `TEST-REPORT.md`.

## Build file cài đặt Windows (.exe NSIS / .msi)

Trên máy Windows có Rust stable + Node 24 (+ WebView2 runtime, Windows 10/11
thường đã có):

```powershell
npm install
npm run build
# Ket qua: src-tauri\target\release\bundle\nsis\*.exe
#          src-tauri\target\release\bundle\msi\*.msi
```

Hoặc dùng GitHub Actions: đẩy project lên GitHub rồi chạy workflow
**Build Windows (NSIS + MSI)** (`.github/workflows/build-windows.yml`) trên
`windows-latest` — workflow chạy test core + test JS, build bundle và upload
artifact `duplicate-file-cleaner-windows`.

Chạy thử khi phát triển: `npm run dev` (Tauri dev, frontend qua server tĩnh
cổng 1420).

## Lưu ý an toàn

- Xóa mặc định vào Recycle Bin; xóa vĩnh viễn luôn có hộp thoại đỏ.
- Chương trình không tự xóa file nào; mọi thao tác xóa đều qua xác nhận.
- File nhạy cảm chỉ được đánh dấu, không tự tick xóa, không hiện giá trị thật.

## Đóng góp

Dự án hoan nghênh báo lỗi, đề xuất tính năng và Pull Request từ cộng đồng.
Đọc [CONTRIBUTING.md](CONTRIBUTING.md) để biết cách chạy dự án, kiểm thử
và các nguyên tắc an toàn dữ liệu bắt buộc. Giới thiệu chi tiết:
https://kha.is-a.dev/2026/12/19/gioi-thieu-duplicate-file-cleaner.html/

## Giấy phép

Phát hành theo [giấy phép MIT](LICENSE). Bạn được dùng, sao chép, sửa đổi
và phân phối lại, kể cả cho mục đích thương mại, miễn là giữ thông báo bản
quyền và nội dung giấy phép.
