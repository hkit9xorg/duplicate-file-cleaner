# Chính sách bảo mật

Duplicate File Cleaner xử lý file trên máy người dùng và có tính năng
đánh dấu file chứa thông tin nhạy cảm, nên báo cáo bảo mật được xử lý
ưu tiên.

## Báo lỗ hổng

- Nếu repo bật tính năng báo cáo riêng tư, hãy dùng mục **Security →
  Report a vulnerability** trên GitHub để gửi báo cáo kín.
- Nếu không thấy mục đó, hãy mở một Issue chỉ ghi ngắn gọn rằng bạn phát
  hiện vấn đề bảo mật và đề nghị kênh liên hệ riêng. **Không** đăng chi
  tiết khai thác, mật khẩu, token hay dữ liệu thật của bất kỳ ai lên
  Issue công khai.

Khi báo cáo, vui lòng kèm: phiên bản app, phiên bản Windows, mô tả tác
động, các bước tái hiện bằng dữ liệu mẫu đã che thông tin riêng tư.

## Phạm vi quan tâm

- Xóa nhầm hoặc xóa vượt quá lựa chọn của người dùng.
- Hiển thị, ghi log, xuất báo cáo hoặc lưu cache chứa giá trị nhạy cảm
  thật (mật khẩu, token, private key...).
- Đường dẫn file bị xử lý sai khiến thao tác chạm vào file ngoài phạm vi
  người dùng đã chọn.
- Tự động tick chọn xóa file nhạy cảm.

## Cam kết

Người bảo trì sẽ xác nhận đã nhận báo cáo, trao đổi cách khắc phục và ghi
nhận người báo cáo trong ghi chú phát hành nếu người báo cáo đồng ý.
Vui lòng cho dự án thời gian khắc phục trước khi công bố chi tiết.
