## 🧹 Bản nhỏ: gom chữ giao diện về một file, web demo khớp với hub hơn

> [!TIP]
> Bản này không thêm tính năng mới trong hub, giao diện và cách dùng như trước. Cài đặt và tài khoản đã lưu được giữ nguyên. Bạn có thể cập nhật ngay trong hub.

### 🌐 Web demo

- Nhãn nút, menu và hộp thoại **Cài đặt** dùng chung nội dung với hub, nên hai bên không còn lệch nhau.
- Trang **Bảo mật** giống hub: chỉ khi đã đặt PIN mới hiện **Tắt khóa PIN** và **Khóa ngay**.
- Mục **Xóa bộ làm việc** chỉ hiện khi đã lưu ít nhất một bộ.

### 🔧 Bên trong (cho người sửa mã)

- Thêm `ui/ui.json`: chứa chữ của thanh trên, sidebar, các menu **⋯** / **Nhóm ▾** và hộp thoại **Cài đặt**. File được nhúng vào hub lúc build, nên sửa xong cần build lại.
- Thứ tự mục trong menu **⋯** và trang **Chung** của **Cài đặt** cũng lấy từ file này.
- Thêm `src/labels.rs` để đọc file, kèm một test kiểm tra `ui.json`; thêm thư viện `serde_json`.
- Thay đổi trong `ui/` giờ cũng kích hoạt tự động phát hành.
