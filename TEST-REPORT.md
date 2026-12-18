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
- Build bundle `.exe` (NSIS) / `.msi`: **chưa có file exe/msi thật**.
  `cargo check` cho `src-tauri` trên Linux dừng ở thiếu thư viện hệ thống
  `gdk-3.0`/WebKit; check chéo `dup-core` cho target Windows dừng ở
  `libsqlite3-sys` cần MSVC `lib.exe`/Windows SDK headers không có trên VM.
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
