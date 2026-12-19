# Đóng góp cho Duplicate File Cleaner

Cảm ơn bạn đã quan tâm. Dự án hoan nghênh báo lỗi, đề xuất tính năng,
sửa lỗi, cải thiện giao diện, tài liệu và bản dịch. Mọi người đều có thể
mở Issue và gửi Pull Request (PR) từ bản fork của mình.

## Trước khi bắt đầu

- Tìm trong [Issues](https://github.com/hkit9xorg/duplicate-file-cleaner/issues)
  xem vấn đề đã có người báo chưa.
- Với thay đổi lớn (thêm tab, đổi cách quét, đổi định dạng dữ liệu lưu),
  hãy mở Issue trao đổi trước để tránh làm xong rồi phải sửa lại nhiều.
- Không đưa dữ liệu thật của bạn hay người khác vào Issue, PR, ảnh chụp
  màn hình hoặc dữ liệu test: không mật khẩu, token, email, số điện thoại
  thật, không đường dẫn chứa thông tin riêng tư. Hãy dùng dữ liệu mẫu.

## Báo lỗi và đề xuất

Dùng mẫu **Báo lỗi** hoặc **Đề xuất tính năng** khi tạo Issue. Với lỗi,
thông tin quan trọng nhất là: phiên bản app, phiên bản Windows, các bước
tái hiện, kết quả mong đợi và kết quả thực tế. Nếu lỗi liên quan đến xóa
file, hãy ghi rõ file bị ảnh hưởng theo cách đã che thông tin riêng tư.

Lỗ hổng bảo mật không báo công khai kèm chi tiết khai thác; xem
[SECURITY.md](SECURITY.md).

## Chạy dự án để phát triển

Yêu cầu: Rust stable, Node.js 24. Để build bản cài đặt Windows cần thêm
WebView2 runtime (Windows 10/11 thường đã có sẵn).

```powershell
npm install
npm run dev
```

Lõi quét nằm ở `crates/dup-core` (Rust thuần, không phụ thuộc Tauri) nên
test lõi chạy được cả trên Linux/macOS. Giao diện ở `src/` là
HTML/CSS/JavaScript thuần, chạy offline, không dùng CDN.

## Kiểm thử trước khi gửi PR

Chạy đủ ba lệnh sau và ghi kết quả vào mô tả PR:

```bash
cargo test -p dup-core
npm test
npm run check
```

Nếu thay đổi chạm vào thao tác file trên Windows (xóa, Recycle Bin,
clipboard, hardlink, đường dẫn dài), hãy kiểm tra thêm trên Windows thật
với thư mục test riêng, không thử trên dữ liệu quan trọng. PR cần nêu rõ
phần nào đã kiểm tra trên Windows và phần nào chưa.

## Nguyên tắc an toàn không được phá vỡ

Đây là phần mềm dọn file, nên các nguyên tắc sau là bắt buộc:

1. Không bao giờ tự xóa file. Mọi thao tác xóa đều phải qua xác nhận của
   người dùng, mặc định đưa vào Recycle Bin.
2. Không xóa sạch mọi bản của một nhóm file trùng mà không cảnh báo rõ
   và bắt xác nhận thêm.
3. File nhạy cảm (chứa mật khẩu, email, số điện thoại, token...) không
   bao giờ bị tự động tick chọn xóa; người dùng tự quyết định.
4. Không hiển thị, ghi log hay xuất báo cáo chứa giá trị nhạy cảm thật;
   chỉ hiện số lượng và gợi ý đã che.
5. Quét nhạy cảm là lượt quét riêng do người dùng bấm; lượt quét file
   trùng không tự đọc nội dung file để tìm thông tin nhạy cảm.
6. App chạy offline: không thêm CDN, không gửi dữ liệu người dùng ra
   mạng. Tính năng cần mạng phải được trao đổi và duyệt riêng.

## Gửi Pull Request

1. Fork repo, tạo nhánh từ `main` với tên ngắn gọn, ví dụ
   `fix/quet-thu-muc-rong` hoặc `feat/xuat-bao-cao`.
2. Mỗi PR giải quyết một việc; tránh gộp nhiều thay đổi không liên quan.
3. Điền đầy đủ mẫu mô tả PR: thay đổi gì, vì sao, đã test thế nào,
   ảnh giao diện trước/sau nếu có thay đổi giao diện (dùng dữ liệu mẫu).
4. Giữ phong cách code hiện có; giao diện và thông báo cho người dùng
   dùng tiếng Việt có dấu.
5. Kiên nhẫn chờ review. Người bảo trì có thể đề nghị sửa thêm trước khi
   hợp nhất; đó là chuyện bình thường của dự án cộng đồng.

## Giấy phép

Giấy phép của dự án được công bố trong file `LICENSE` ở thư mục gốc khi
đã chốt. Nếu bạn định đóng góp một phần lớn mà chưa thấy file `LICENSE`,
hãy mở Issue hỏi trước để hai bên thống nhất rõ ràng.
