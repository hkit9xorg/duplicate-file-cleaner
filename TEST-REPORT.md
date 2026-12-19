# Báo cáo kiểm thử — Duplicate File Cleaner

Ngày kiểm thử: 18/12/2026. Môi trường: Linux x86_64 (VM), Rust stable
1.100.1 (rustup minimal cài vào home), Node 24.22.1. **Chưa có máy
Windows trong môi trường này** — phần Windows-only ghi rõ ở mục 4.

## 1. Test lõi Rust (`dup-core`) — 22/22 pass

Lệnh: `cargo test -p dup-core` → 12 test core + 10 test sensitive,
0 fail, 0 warning. Fixture tạo file thật trong thư mục tạm.

Core (`crates/dup-core/tests/core_tests.rs`):

- `duplicates_grouped_same_size_different_content_not` — file trùng thật
  gom nhóm; file cùng size khác nội dung không gom.
- `large_files_same_head_tail_different_middle_not_grouped` — file
  >128 KB cùng 64 KB đầu/cuối, khác ở giữa: partial giống, full khác,
  không gom nhóm.
- `small_files_partial_equals_full_and_grouped` — file ≤128 KB partial
  bằng full hash, gom nhóm đúng.
- `filters_extension_min_max_exclude_hidden` — lọc extension, min/max
  size, thư mục loại trừ, file ẩn.
- `cache_reused_until_mtime_changes_and_not_created_when_disabled` —
  SQLite cache được dùng lại; đổi mtime thì hash lại và kết quả đổi đúng;
  `use_cache=false` không tạo file cache.
- `cancel_before_scan_returns_quickly_with_cancelled_flag` — hủy quét
  trả nhanh, `cancelled=true`.
- `rename_validation_and_success` — tên cấm/trùng bị chặn, rename đúng.
- `paste_copy_clash_cut_move_and_same_dir` — paste trùng tên ra
  ` - Copy`, ` - Copy (2)`; cut move thật; copy cùng thư mục tạo bản sao.
- `delete_permanent_per_file_errors_do_not_block` — xóa vĩnh viễn từng
  file, lỗi một file không chặn file khác.
- `long_path_conversions` — `C:\` → `\\?\C:\`, UNC → `\\?\UNC\`, đã có
  prefix giữ nguyên, relative giữ nguyên, strip ngược đúng.
- `groups_fully_selected_detection` — phát hiện nhóm bị chọn 100%.
- `file_preview_masks_sensitive_and_flags_images` — preview che thông
  tin nhạy cảm, nhận diện ảnh.

Nhạy cảm (`crates/dup-core/tests/sensitive_tests.rs`, fixture dữ liệu giả):

- `detects_password_email_vietnamese_phone_with_counts_and_lines` —
  password/email/SĐT Việt Nam (cả `+84` và dấu ngăn cách) đúng counts +
  số dòng.
- `placeholder_passwords_and_other_keys_not_flagged` — placeholder
  (`***`, `example`, `your_password`, `changeme`...) và khóa
  api_key/token/secret trong nội dung không bị gắn.
- `long_digit_strings_are_not_phone_numbers` — chuỗi số dài/timestamp
  không nhận nhầm SĐT.
- `too_large_text_file_skipped_and_counted` — file text vượt giới hạn
  dung lượng bị bỏ qua và đếm `skipped_too_large`.
- `binary_file_skipped_and_counted` — file binary (NUL) bị bỏ qua, đếm
  `skipped_binary`.
- `utf16le_bom_content_is_read` — đọc được UTF-16LE có BOM.
- `sensitive_filenames_flagged_even_without_content_match` — `.env`,
  `credentials` gắn theo tên file.
- `mask_sensitive_text_masks_all_kinds` — che password/email/SĐT; test
  cũng assert JSON serialize của finding **không chứa giá trị thật** của
  fixture (chỉ dạng đã che).
- `duplicate_scan_never_reports_sensitive_data` — quét trùng không tạo
  finding nhạy cảm (lượt quét riêng đúng yêu cầu).
- `detect_toggles_gate_each_kind` — tắt từng loại nhận diện hoạt động.

## 2. Test frontend JS — 26/26 pass

Lệnh: `npm test` (`node --test tests/`) → 26 pass, 0 fail.
`npm run check` (`node --check` 4 file JS) → OK.

Bao phủ: selection click/Ctrl toggle/Shift range/anchor, mũi tên,
Shift+mũi tên, Ctrl+A logic, autoSelect giữ cũ nhất/mới nhất/đường dẫn
ngắn nhất/bỏ chọn, **autoSelect không tick file nhạy cảm** (theo id và
path), fullySelectedGroups, virtual-list `computeRange` các biên
(total=0, clamp cuối, scroll âm, viewport cao hơn nội dung), **50.000
dòng chỉ render cửa sổ nhỏ**, flattenGroups/fileIndex xuyên suốt.

## 3. Kiểm tra giao diện demo + compile-check chéo

- Server tĩnh + Chromium headless chụp giao diện demo (dữ liệu mẫu):
  `docs/screenshot-demo-file-trung.png` (8 nhóm mẫu, badge nhạy cảm trên
  dòng trùng, Tự động chọn tick 11 file và giữ lại 1 file nhạy cảm),
  `docs/screenshot-demo-nhay-cam.png` (tab File nhạy cảm 4 file, gợi ý
  đã che, preview đã che). HTML/CSS/JS tải 200, không lỗi cú pháp.
- **Clipboard Windows compile-check**: crate tạm include nguyên
  `src-tauri/src/core/clipboard.rs` + đoạn ShellExecute Properties,
  `cargo check --target x86_64-pc-windows-msvc` → **pass** (windows crate
  0.58). Lần chạy đầu phát hiện 2 lỗi API thật (`GlobalFree` nằm ở
  `Win32::Foundation`, `SetClipboardData` nhận `HANDLE` không phải
  `Option<HANDLE>`) và đã sửa.
- `cargo fmt` toàn bộ Rust: OK. JSON/YAML cấu hình parse OK. Icon PNG/ICO
  hợp lệ (ICO 7 cỡ 16–256).

## 4. Chưa kiểm chứng được trên Windows (nói thẳng)

Chưa chạy thật trên Windows nên các mục sau **chưa được xác nhận hành vi
thực tế**, mới dừng ở compile-check/đọc API:

- Clipboard `CF_HDROP` copy/cut/dán qua lại với Explorer thật.
- Đưa file vào Recycle Bin bằng crate `trash` trên Windows (test tự động
  chỉ chạy xóa vĩnh viễn trên Linux).
- `explorer /select,"path"`, Properties qua ShellExecute, dialog chọn
  thư mục, kéo-thả thư mục vào cửa sổ Tauri.
- Build bundle `.exe` (NSIS) / `.msi`: đã build thành công trên CI
  Windows, xem mục 6. (Tại thời điểm viết mục này, `cargo check` cho
  `src-tauri` trên Linux dừng ở thiếu `gdk-3.0`/WebKit và check chéo
  `dup-core` cho target Windows dừng ở `libsqlite3-sys` cần MSVC
  `lib.exe`/Windows SDK headers không có trên VM.)
- Hiệu năng quét thư mục thật lớn trên SSD/HDD Windows.

Cách build thật: trên Windows chạy `npm install && npm run build`, hoặc
đẩy lên GitHub và chạy workflow `.github/workflows/build-windows.yml`
(windows-latest: test core + JS, build NSIS/MSI, upload artifact). Sau
khi có bản build, cần test tay checklist: copy/cut/dán với Explorer,
Recycle Bin, /select, Properties, kéo-thả, đường dẫn >260 ký tự, quét
thư mục thật có file khóa quyền.

## 5. Điểm lệch đặc tả và lý do

- Tách `crates/dup-core` khỏi `src-tauri` để test lõi độc lập trên Linux;
  cấu trúc còn lại bám đặc tả.
- CSS tự viết thay Tailwind để chạy offline, không phụ thuộc CDN.
- Event thống nhất `scan:group_found` (đặc tả có chỗ ghi
  `scan:found_group`); bổ sung `resume_scan`, `pick_folders`,
  `get_preview`, `copy_paths_text`, `open_properties`,
  `start_sensitive_scan`, events `sensitive:*` và `scan:error`/
  `sensitive:error`.
- Đánh dấu nhạy cảm: công tắc mặc định BẬT nhưng chỉ chạy khi bấm nút
  riêng "Quét nhạy cảm" (theo cách hiểu đã báo anh Kha, ghi trong README).
- Row virtual list cao đồng nhất 34px (kể cả header nhóm) thay vì
  36/30px + prefix-sum — đơn giản và đúng khi cuộn.
- Tập xóa hiệu lực: checkbox đã tick nếu có, ngược lại file đang chọn.
- Lượt quét nhạy cảm có ngoại lệ hidden: file ẩn tên nhạy cảm (`.env`,
  `.env.*`) vẫn được xét dù `skip_hidden=true` (thư mục ẩn vẫn bị cắt);
  quét trùng không có ngoại lệ này.
- `skip_system=false` thì vẫn quét được `$RECYCLE.BIN`/
  `System Volume Information` nếu người dùng chủ động tắt bảo vệ
  (mặc định bật = bỏ qua).

## 6. CI build Windows trên GitHub Actions — thành công (18/12/2026)

- Repo riêng tư `hkit9xorg/duplicate-file-cleaner`, workflow
  "Build Windows (NSIS + MSI)" run #1:
  https://github.com/hkit9xorg/duplicate-file-cleaner/actions/runs/50332633241
- Chạy 22:58:56 → 23:13:25 Asia/Saigon 18/12/2026 (14 phút 29 giây),
  kết quả **completed / success**, head commit `d2d845c`.
- Các bước chính đều success: Test crate lõi `cargo test -p dup-core
  --release` trên windows-latest (22:59:30 → 23:02:09), Test frontend
  `npm test` + `npm run check`, Build Tauri bundle NSIS + MSI
  (23:02:11 → 23:12:08), Upload installer.
- Artifact `duplicate-file-cleaner-windows` (9.717.928 byte) đã tải về và
  giải nén; installer đặt trong thư mục bàn giao của goal:

  | File | Dung lượng | SHA-256 |
  | --- | ---: | --- |
  | `Duplicate File Cleaner_0.1.0_x64-setup.exe` (NSIS) | 2.657.785 byte | `45ec498ec92a6fd439ba220e45ee9f1544f138b9978e9d8893e32d637d8f8253` |
  | `Duplicate File Cleaner_0.1.0_x64_vi-VN.msi` | 3.731.456 byte | `c68d61fc87bb4c3d94777d3db3fdc7eae0b9ef234c229167f9d7bc6a72150110` |
  | `Duplicate File Cleaner_0.1.0_x64_en-US.msi` | 3.731.456 byte | `a8ba35ea1524616e8499369ecde567238295d4be4ce5c6b6f44c233a02da60a6` |

- Kiểm tra định dạng: `.exe` là PE32 GUI cho MS Windows, Nullsoft
  Installer self-extracting archive (magic `MZ`); `.msi` là MSI Installer
  database x64 (magic OLE `D0 CF 11 E0`), bản vi-VN code page 1258,
  bản en-US code page 1252.
- Vẫn **chưa test tay hành vi runtime trên Windows thật**: clipboard
  CF_HDROP copy/cut/dán qua lại Explorer, Recycle Bin, `explorer
  /select`, Properties, kéo-thả thư mục, đường dẫn >260 ký tự và hiệu
  năng quét thư mục thật. Cần cài thử trên PC Windows và chạy checklist
  ở mục 4.

## 7. Sửa lỗi giật màn hình khi quét — v0.1.1 (18/12/2026)

Anh Kha chạy thật bản 0.1.0 và báo vùng trạng thái quét giật: nội dung
trạng thái dài/ngắn thay đổi liên tục (ví dụ quét nhạy cảm đã duyệt
517302 file kèm đường dẫn dài) làm vùng này cao/thấp thất thường, kéo
theo các phần khác tính lại vị trí. Tiền tố đường dẫn dài `\\?\` cũng
lộ ra giao diện.

Nguyên nhân: `.scan-status` chỉ có `min-height`, không cố định chiều
cao, không `nowrap`/ellipsis nên text dài tự xuống dòng; hàng nút quét
còn `flex-wrap` nên khối tiến độ có thể bị đẩy xuống dòng dưới.

Cách sửa (chỉ frontend, thêm `src/js/format.js`):
- Vùng tiến độ cố định 31px, dòng trạng thái đúng một dòng 18px,
  `nowrap` + ellipsis; tách phần số liệu và đường dẫn thành hai phần
  tử riêng, đường dẫn rút gọn ở giữa (giữ tên file), tooltip giữ
  đường dẫn đầy đủ.
- Số liệu định dạng phân cách nghìn kiểu Việt Nam (517.302) và
  `tabular-nums` để số nhảy không rung ngang.
- Cập nhật trạng thái tối đa khoảng 10 lần/giây (finished/error cập
  nhật ngay), không mất sự kiện kết quả.
- Bỏ tiền tố `\\?\` và `\\?\UNC\` khi hiển thị ở mọi nơi (trạng thái,
  bảng, preview, chip thư mục, tooltip, thông báo); đường dẫn gốc để
  thao tác file giữ nguyên.
- Cố định thêm các vùng động dễ gây giật: thanh trạng thái dưới
  (32px, một dòng), chiều rộng nút Quét/Tạm dừng/Hủy/tab/preview/theme,
  header preview, chip thư mục, banner demo; ô "Chỉ file nhạy cảm"
  giữ chỗ bằng `visibility` thay vì biến mất.
- Nâng phiên bản 0.1.0 → 0.1.1.

Kiểm chứng:
- `npm test`: 31/31 đạt (thêm 5 test cho `format.js`: bỏ tiền tố
  `\\?\`/`\\?\UNC\`, định dạng số, rút gọn đường dẫn).
  `npm run check` đạt.
- Đo bằng Chromium headless (demo ngoài Tauri, cửa sổ 1280×820 và
  900×700): bơm trạng thái dài đúng ví dụ của anh, chiều cao
  `.progress-wrap` giữ nguyên 31px, `#scanStatus` 18px, vị trí
  `.quickbar` bên dưới không đổi (top 325,0625px ở cả ba trạng thái
  ngắn/dài/ngắn), thanh trạng thái dưới giữ 32px. Ảnh:
  `docs/screenshot-fix-layout-shift.png`.

Bổ sung cùng bản 0.1.1 theo yêu cầu 23:35 18/12/2026 — **loại trừ
theo định dạng**: ô nhập "Loại trừ định dạng" cạnh bộ lọc loại file
(placeholder `d.ts, map, log, tmp`), nhận danh sách ngăn cách bằng
dấu phẩy/chấm phẩy/khoảng trắng/xuống dòng, tự bỏ `.`/`*.` ở đầu,
không phân biệt hoa thường, mặc định trống. Khớp theo hậu tố
`.<định dạng>` nên đuôi ghép `d.ts` khớp `index.d.ts`; file không có
đuôi không bị loại trừ. Áp dụng cho cả quét file trùng và quét nhạy
cảm (`exclude_extensions` trong `ScanConfig`, lọc ngay ở tầng duyệt
file trước khi đọc metadata/hash/kiểm tra nội dung), trạng thái và
tổng kết hiện "bỏ qua loại trừ N" khi N > 0, danh sách lưu
localStorage (`dup-cleaner-exclude-extensions`). Ô nhập một dòng cố
định chiều cao, gõ dài cuộn ngang, không đổi chiều cao vùng cấu hình
(đo lại: toolbar 293,0625px, quickbar top 325,0625px như trước khi
thêm ô nhập). Test bổ sung: Rust 24/24 (thêm test loại trừ đuôi đơn +
đuôi ghép + hoa thường cho quét trùng và quét nhạy cảm), JS 32/32
(thêm test parse danh sách loại trừ).

CI bản 0.1.1: commit chống giật `552c323` (run #2 thành công), commit
thêm loại trừ định dạng `7b4bc88` (run #3 lỗi build Tauri do
`src-tauri/src/commands/scanner.rs` thiếu trường mới
`skipped_excluded_extension` ở hai hàm finished rỗng), commit sửa
`4831012`. Run #4
https://github.com/hkit9xorg/duplicate-file-cleaner/actions/runs/50340512453
**completed / success** ngày 18/12/2026. Installer 0.1.1 đã tải về
thư mục bàn giao của goal:

| File | Dung lượng | SHA-256 |
| --- | ---: | --- |
| `Duplicate File Cleaner_0.1.1_x64-setup.exe` (NSIS) | 2.661.975 byte | `c8ec351d727bca8a286bac38a781bba5cf914c0d7b142771424662041fbccf02` |
| `Duplicate File Cleaner_0.1.1_x64_vi-VN.msi` | 3.735.552 byte | `017a07dc73e7a3eefa8909096d86ab55dba15752ffb4bad6305b13ed2e196e33` |
| `Duplicate File Cleaner_0.1.1_x64_en-US.msi` | 3.735.552 byte | `a034606d3144e35beb7293b9adf2c16d290e9b7a4361c9892d300864009d1f5a` |

Chưa tạo Release 0.1.1 (Muse chính tạo qua web UI), chưa xóa release
v0.1.0. Hành vi runtime trên Windows thật vẫn cần anh cài thử lại bản
0.1.1 để xác nhận hết giật và loại trừ định dạng đúng ý.

## 8. Loại trừ thư mục thư viện/build — v0.1.2 (18/12/2026)

Theo yêu cầu 23:48 18/12/2026 (anh là IT, cài nhiều thư viện, code nhiều
ngôn ngữ): thêm tùy chọn **Bỏ qua thư mục thư viện/build**, mặc định BẬT,
cắt tỉa theo TÊN thư mục ở bất kỳ cấp nào trong cả quét file trùng và
quét nhạy cảm, ngay khi duyệt (không đi vào trong). Ô **Loại trừ thư mục**
điền sẵn danh sách 40 tên (node_modules, bower_components, .next, .nuxt,
.angular, .svelte-kit, .turbo, .parcel-cache, .vite, __pycache__, .venv,
venv, .tox, .mypy_cache, .pytest_cache, .ruff_cache, .eggs,
site-packages, target, .gradle, vendor, .git, .svn, .hg, .idea, .vs,
.cache, .terraform, .serverless, Pods, DerivedData, .dart_tool,
.pub-cache, cmake-build-debug, cmake-build-release, CMakeFiles,
vcpkg_installed, .build, _build, .stack-work), sửa được, nút **Mặc định**
khôi phục, cả công tắc lẫn danh sách lưu localStorage. Cố ý không gồm tên
phổ thông bin/obj/packages/dist/build/out/coverage/env/lib/deps/tmp/
temp/release/debug. Tắt tùy chọn thì ô nhập mờ và quét toàn bộ. Thư mục
gốc chọn trực tiếp trùng tên trong danh sách vẫn được quét, chỉ thư mục
con trùng tên bị bỏ qua. Trạng thái/tổng kết hiện "bỏ qua N thư mục thư
viện" trên cùng dòng cố định chiều cao. Backend: `exclude_dir_names`
trong ScanConfig (mặc định là danh sách trên), bộ đếm
`skipped_excluded_dir` trong progress/finished của cả hai lượt quét.

Kiểm thử: Rust core **27/27** (thêm 3 test: node_modules nhiều cấp + hoa
thường + vendor bị bỏ qua ở quét trùng, build/dist không bị loại, danh
sách trống quét bình thường, thư mục gốc tên node_modules vẫn quét được,
áp dụng cho quét nhạy cảm), JS **34/34** (thêm test parse danh sách thư
mục, danh sách mặc định không chứa tên phổ thông, khôi phục mặc định),
`npm run check` đạt. Screenshot demo:
`docs/screenshot-loai-tru-thu-muc-thu-vien.png`.

CI bản 0.1.2: commit `0ccd214`, run #5
https://github.com/hkit9xorg/duplicate-file-cleaner/actions/runs/50342677556
**completed / success** ngày 18/12/2026. Installer 0.1.2 đã tải về thư
mục bàn giao của goal:

| File | Dung lượng | SHA-256 |
| --- | ---: | --- |
| `Duplicate File Cleaner_0.1.2_x64-setup.exe` (NSIS) | 2.664.702 byte | `a690938ef88bb4b71bfdc9a2102abf1a1d7f64ba118ee9a5303a111ec6216ae8` |
| `Duplicate File Cleaner_0.1.2_x64_vi-VN.msi` | 3.739.648 byte | `f4814ac8c15567cc2964e8649d36e1650716c3038b334f918aa54ed41829677e` |
| `Duplicate File Cleaner_0.1.2_x64_en-US.msi` | 3.739.648 byte | `abf2f38a4d7ef50136ffb9346fa8c894608680e12e1030c9d1ec58b869b6c10e` |

Release v0.1.1/v0.1.2 chưa tạo (Chrome máy anh tạm offline; Muse chính
tạo Release gộp nội dung khi khả dụng). Cần anh cài thử 0.1.2 quét lại
thư mục code để xác nhận số file duyệt giảm mạnh và hết giật.

## 9. Gói 1 IT — v0.2.0 (18/12/2026)

Anh chốt làm cả ba gói tính năng theo thứ tự; gói 1 gồm:

- **File nhạy cảm và Git**: sau quét nhạy cảm tự kiểm tra trạng thái Git
  bằng `git ls-files`/`git check-ignore` (chỉ đọc, gom theo repo; không
  có git thì nhãn "Không kiểm tra được Git"). Nhãn: Đang bị Git theo dõi
  (đỏ, kèm cảnh báo gỡ khỏi repo + đổi mật khẩu/token), Đã được
  .gitignore che, Chưa theo dõi chưa che, Không thuộc repo. Nút **Thêm
  vào .gitignore** trong preview chỉ chạy sau modal xác nhận nêu rõ file
  .gitignore và dòng sẽ thêm; không chạy git rm/commit/push, không trùng
  dòng, escape ký tự đặc biệt.
- **Nhận diện nhạy cảm mở rộng** (bật/tắt từng loại): API key/token
  (api_key, access_token, auth_token, client_secret, Bearer), private
  key, chuỗi kết nối database có mật khẩu (URL scheme + ADO.NET), JWT.
  Chỉ số lượng/dòng/gợi ý đã che; mật khẩu trong chuỗi kết nối không đếm
  trùng, JWT dưới khóa token chỉ đếm một lần, placeholder your_* bỏ qua.
  Preview che cả các loại mới.
- **Thư viện ngốn đĩa**: nút quét riêng + tab Thư viện, chỉ stat dung
  lượng, liệt kê từng thư mục thư viện/build kèm project, dung lượng, số
  file, tổng theo loại + tổng chung, sắp giảm dần, tiến độ một dòng cố
  định; xóa thư mục vào Recycle Bin qua command riêng với xác nhận rõ
  dung lượng.
- **Hồ sơ quét**: mẫu Code IT / Tài liệu / Ảnh + Video / Toàn bộ ổ; lưu/
  áp dụng/xóa hồ sơ riêng (thư mục, loại trừ định dạng/thư mục, bộ lọc,
  giới hạn nhạy cảm) trong localStorage; nhớ 10 thư mục gần đây.

Kiểm thử: Rust core **33/33** (thêm test Git repo thật tạm:
tracked/ignored/untracked/no_repo, thêm .gitignore một lần + escape,
thống kê thư viện lồng nhau + thư mục gốc là thư viện, nhận diện mới +
tắt từng loại + che giá trị), JS **43/43** (thêm tools.test.js: hồ sơ,
thư mục gần đây, tổng thư viện, nhãn Git, CSV/HTML, phiên quét, dHash),
`npm run check` đạt. Screenshot: `docs/screenshot-goi1-it.png`.

CI bản 0.2.0: commit `7f382b3`, run #6
https://github.com/hkit9xorg/duplicate-file-cleaner/actions/runs/50344824912
**completed / success** ngày 18/12/2026. Installer 0.2.0:

| File | Dung lượng | SHA-256 |
| --- | ---: | --- |
| `Duplicate File Cleaner_0.2.0_x64-setup.exe` (NSIS) | 2.714.356 byte | `8b32990c570445b498103caf35448f3e44b4883ff84286d36b89fb010dfcd4a7` |
| `Duplicate File Cleaner_0.2.0_x64_vi-VN.msi` | 3.813.376 byte | `4d3fe9fa75ffbc80ad1674834caaf1c7201cab4409752707a945e5b5feec7b79` |
| `Duplicate File Cleaner_0.2.0_x64_en-US.msi` | 3.813.376 byte | `05f97c9ab9a6ff6bc5fc67755ee4ca56a78e208ca804571af86f4e8f5090e02a` |

Chưa tạo Release (Muse chính tạo khi Chrome máy anh khả dụng). Cần anh
cài thử: quét nhạy cảm trong thư mục code có repo Git, quét thư viện,
áp dụng hồ sơ mẫu.

## 10. Gói 2 Dọn đĩa — v0.3.0 (18/12/2026)

- **Tab Dọn đĩa**: quét riêng chỉ đọc metadata, tôn trọng loại trừ thư
  mục thư viện/định dạng; tìm file lớn (ngưỡng MB chỉnh được, mặc định
  500 MB), file cũ không sửa quá 6 tháng/1 năm/2 năm (hoặc không xét),
  file 0 byte, thư mục rỗng thật và shortcut .lnk hỏng (parser
  MS-SHLLINK tối thiểu đọc LocalBasePath/CommonPathSuffix/bản Unicode,
  fallback RelativePath, mở rộng biến môi trường; đích không tồn tại mới
  báo, hiện đích đã mất). Một file có thể mang nhiều nhãn (lớn + cũ).
  Lọc theo loại, dùng chung bảng ảo/chọn/checkbox/preview, xóa file và
  thư mục rỗng vào Recycle Bin có xác nhận; không tự xóa. Giới hạn
  200.000 mục, báo rõ nếu chạm giới hạn.
- **Xuất báo cáo mọi tab**: CSV (UTF-8 BOM, quote đúng chuẩn, Excel đọc
  tiếng Việt) và HTML (escape nội dung) qua hộp chọn nơi lưu; báo cáo
  nhạy cảm chỉ gồm số lượng/trạng thái Git, không có giá trị thật.
- **Phiên quét**: lưu JSON toàn bộ kết quả + cấu hình, mở lại nạp dữ
  liệu và chuyển tab phù hợp; sau mỗi lượt quét dòng trạng thái so sánh
  tổng nhóm/file nhạy cảm/thư viện/dọn đĩa với phiên trước.
- **Thu gọn cấu hình**: nút ẩn/hiện các hàng cấu hình, lưu lựa chọn, trả
  chiều cao cho bảng kết quả; vùng trạng thái vẫn cố định một dòng.

Kiểm thử: Rust core **34/34** (thêm test dọn đĩa: file lớn/cũ/0 byte,
thư mục rỗng lồng nhau, node_modules bị cắt tỉa, .lnk hỏng tự dựng bytes
và .lnk hợp lệ không bị báo), JS **43/43**, `npm run check` đạt.
Screenshot: `docs/screenshot-goi2-don-dia.png`.

CI bản 0.3.0: commit chính `a5c8caf`, commit sửa `7dade4a` (run #7
failure do thiếu phần command mới trong tools.rs; đã bổ sung và chạy
lại), run #8
https://github.com/hkit9xorg/duplicate-file-cleaner/actions/runs/50347725631
**completed / success** ngày 18/12/2026. Installer 0.3.0:

| File | Dung lượng | SHA-256 |
| --- | ---: | --- |
| `Duplicate File Cleaner_0.3.0_x64-setup.exe` (NSIS) | 2.743.645 byte | `21d454d3530f7bb78dce4bfa5652d3eadd8dcdc87acdc2265e9a6fc637235085` |
| `Duplicate File Cleaner_0.3.0_x64_vi-VN.msi` | 3.850.240 byte | `d20751f4da2c945dcf0661f5b4eb22d82a7cd2e8f1ec1ffc0cceb92d9963239d` |
| `Duplicate File Cleaner_0.3.0_x64_en-US.msi` | 3.850.240 byte | `eb30c8a90066e2374cfc9575a15882aa1c2f271f3da521d41731c4ade1485661` |

Chưa tạo Release (Muse chính tạo khi Chrome máy anh khả dụng). Cần anh
cài thử: quét dọn đĩa trên ổ thật, xuất CSV mở bằng Excel, lưu/mở phiên.

## 11. Gói 3 Trùng nâng cao — v0.4.0 (18/12/2026)

- **Ảnh gần giống (dHash)**: quét riêng jpg/jpeg/png/bmp/webp/gif bằng
  crate `image` (chỉ bật 5 định dạng), tôn trọng loại trừ thư mục thư
  viện/định dạng, ẩn/hệ thống và lọc dung lượng; giải mã song song, thu
  xám 9×8 bằng box-average tự viết, dHash 64-bit, gom nhóm union-find
  theo khoảng cách Hamming ≤ ngưỡng chỉnh được (mặc định 10, giao diện
  0–32). Tab riêng dùng chung bảng ảo/chọn/preview ảnh, hiện độ giống %,
  kích thước ảnh, dHash; tự động chọn giữ cũ/mới/đường dẫn ngắn nhất vẫn
  không tick file nhạy cảm. Giới hạn 20.000 ảnh/lượt và giới hạn giải mã
  30.000px/512MB, báo rõ nếu chạm giới hạn. Ảnh gần giống không phải
  trùng hệt — giao diện cảnh báo xem preview trước khi xóa.
- **Thay bằng hardlink**: ở tab File trùng, tick ô xóa các bản muốn
  thay; file không tick đầu tiên mỗi nhóm là file giữ lại; nhóm tick
  toàn bộ bị bỏ qua và báo trong modal. Modal nêu số file, dung lượng
  tiết kiệm, danh sách thay, cảnh báo file nhạy cảm, cùng ổ NTFS, sửa
  một nơi thấy ở nơi còn lại, metadata theo file giữ. Backend kiểm tra
  file thường, không cùng file, cùng volume (Windows theo ổ/UNC, Unix
  theo device), cùng dung lượng và **băm lại toàn bộ XXH3** chứng minh
  giống hệt ngay trước khi thay; tạo hardlink tạm trong thư mục đích,
  kiểm tra dung lượng link tạm, đổi tên đè lên đích; lỗi trước/trong đổi
  tên thì xóa link tạm, file gốc nguyên vẹn.
- **So sánh A/B**: chọn/nhập thư mục A và B, so theo nội dung
  (dung lượng → partial hash → full hash, không dựa tên), tôn trọng loại
  trừ thư mục/định dạng. Liệt kê A đã có ở B kèm đường dẫn bản trùng,
  chỉ có ở A, chỉ có ở B; lọc theo loại, sắp trùng trước/lớn trước,
  dùng chung bảng ảo/chọn/xóa Recycle Bin có xác nhận. Giới hạn
  200.000 mục, báo rõ nếu chạm giới hạn.
- Xuất CSV/HTML, lưu/mở phiên JSON, so sánh phiên trước, hồ sơ quét và
  thu gọn cấu hình áp dụng cả tab Ảnh gần giống/So sánh A/B; vùng trạng
  thái vẫn cố định một dòng.

Kiểm thử: Rust core **38/38** (thêm 4 test nâng cao: dHash/Hamming,
quét ảnh BMP tự dựng gồm bản nhiễu + bản nhỏ hơn được gom, ảnh nghịch
đảo không gom, node_modules bị cắt tỉa; so sánh A/B phân loại đúng cả
trường hợp cùng dung lượng khác nội dung; hardlink thay file giống hệt
và chia sẻ inode, file khác nội dung/giống hệt đường dẫn bị từ chối và
giữ nguyên, không còn link tạm), JS **43/43** (mở rộng test tóm tắt
phiên cho ảnh giống/A/B; test dHash/grouping đã có từ gói 1),
`npm run check` đạt. Screenshot:
`docs/screenshot-goi3-trung-nang-cao.png` (đã xem trực quan ở
1280×980: hàng cấu hình nâng cao, 6 tab, nút hardlink không vỡ bố cục).

CI bản 0.4.0: commit `da27a88`, run #9
https://github.com/hkit9xorg/duplicate-file-cleaner/actions/runs/50350077328
**completed / success** ngày 18/12/2026. Installer 0.4.0:

| File | Dung lượng | SHA-256 |
| --- | ---: | --- |
| `Duplicate File Cleaner_0.4.0_x64-setup.exe` (NSIS) | 3.115.626 byte | `0616166a63d6fc98817fc0272ad4f902571d99f6d04726e2ea49d86c07e966d7` |
| `Duplicate File Cleaner_0.4.0_x64_vi-VN.msi` | 4.345.856 byte | `1e75590d391bae400c0fac98a592c9702a74c1d348cf42575e350574fabe47de` |
| `Duplicate File Cleaner_0.4.0_x64_en-US.msi` | 4.345.856 byte | `57ac79172c357d03f3bf294b9a55db3e3f5cc9158886c95bd1ad0f68a224c94c` |

Chưa tạo Release (Muse chính gửi từng bản và tạo Release khi Chrome máy
anh khả dụng). Cần anh cài thử trên Windows thật: quét ảnh gần giống
trong thư mục ảnh thật, thay hardlink trên cùng ổ NTFS (kể cả file đang
mở/khác ổ phải báo lỗi an toàn), so sánh A/B với bản sao lưu thật.

## 12. Modal xem danh sách + giữ đường dẫn dài nhất + xuất đã chọn — v0.4.1 (19/12/2026)

- Component danh sách dùng chung cho modal xóa (Recycle Bin/vĩnh viễn/
  xóa sạch nhóm/thư viện/dọn đĩa/ảnh giống/A-B), thay hardlink và thêm
  .gitignore: nút "Xem danh sách (N file)" mở rộng/thu gọn, hiện tên +
  đường dẫn đầy đủ (bỏ tiền tố đường dẫn dài) + dung lượng, cuộn trong
  khung tối đa 220px, render tối đa 500 mục kèm ghi "Hiển thị X/N",
  nút sao chép toàn bộ đường dẫn; đúng 1 mục thì hiện luôn.
- Tự động chọn "Giữ đường dẫn dài nhất": hòa độ dài giữ file mới nhất,
  hòa nữa giữ thứ tự hiện tại; không tick file nhạy cảm (test JS).
- "Xuất đã chọn CSV/TXT": tập hiệu lực = tick ô xóa, chưa tick thì
  bôi đen, trống thì báo lỗi không tạo file. TXT mỗi dòng một đường
  dẫn; CSV UTF-8 BOM, escape dấu phẩy/nháy kép/xuống dòng, cột đường
  dẫn/tên/dung lượng byte + dễ đọc/ngày sửa/nhóm-trạng thái; nhạy cảm
  chỉ ghi loại + trạng thái Git. Tên file kèm ngày giờ.
- Test JS 48/48 pass (thêm keep-longest-path + hòa + nhạy cảm,
  modalListModel, buildSelectedTxt/Csv, tên file xuất), npm run check
  đạt. Screenshot demo modal mở rộng 12 file:
  docs/screenshot-modal-danh-sach-0.4.1.png.

## 13. Tái cấu trúc giao diện — v0.5.0 (19/12/2026)

Danh mục đối chiếu chức năng trước/sau (không mất mục nào; kiểm chứng
bằng so sánh tập id phần tử: 107 id cũ giữ nguyên 100%, chỉ thêm 4 id
mới btnAdvanced/advancedPanel/commonConfig/sensitiveConfigHome):
thêm/loại trừ thư mục, thư mục gần đây, hồ sơ áp dụng/lưu/xóa, lọc
dung lượng/loại file/loại trừ định dạng, ẩn/hệ thống/cache/số luồng,
loại trừ thư mục thư viện + Mặc định, cấu hình nhạy cảm 7 loại + giới
hạn MB, quét trùng/nhạy cảm/thư viện/dọn đĩa/ảnh giống/A-B, lọc dọn
đĩa + lọc A/B, ngưỡng giống, chọn A/B, tạm dừng/hủy, 6 tab, chỉ file
nhạy cảm, tự động chọn 5 chế độ, hardlink, xuất đã chọn CSV/TXT, xuất
báo cáo CSV/HTML, lưu/mở phiên, xóa đã chọn, ẩn/hiện preview, sáng/tối,
preview mở/reveal/Recycle Bin, context menu + toàn bộ phím tắt.

Bố cục mới: phần chung (thư mục/gần đây/hồ sơ/sáng-tối/preview) +
"Cấu hình chung" thu gọn mặc định; mỗi tab chỉ hiện panel riêng;
"Nâng cao" thu gọn chứa tự động chọn (chỉ File trùng/Ảnh giống),
hardlink (chỉ File trùng), xuất/lưu phiên (mọi tab); Tạm dừng/Hủy chỉ
hiện khi đang quét; nút xóa kèm số lượng; nhớ tab + trạng thái thu
gọn/mở rộng qua localStorage. Đo bằng Chromium headless 1280x900:
nút hiện sẵn mặc định 18/tab (So sánh A/B 20 do 2 nút chọn thư mục),
mở cả Cấu hình chung + Nâng cao là 30; trước tái cấu trúc mọi hàng cấu
hình của 6 tab hiện cùng lúc. Screenshot từng tab:
docs/screenshot-0.5.0-tab-*.png và docs/screenshot-0.5.0-nang-cao.png.
Test JS 48/48, npm run check đạt, HTML cân bằng thẻ.
