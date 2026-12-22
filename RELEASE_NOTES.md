## 🎉 Bản cập nhật lớn: quản lý tài khoản ngay trong hub

Bản này thêm bảng **Tài khoản**, nhiều tiện ích cho từng ô và sửa một số lỗi chuột, phím, giao diện.

> [!IMPORTANT]
> Đang chạy hub bản cũ? Bấm chuột phải vào biểu tượng ở khay, chọn **Thoát**, rồi mới mở bản mới.

## ✨ Mới

### 👤 Tài khoản

- Đăng nhập trên trang Roblox, hub lưu phiên (mã hóa bằng DPAPI).
- **Mở** từng tài khoản hoặc **Mở tất cả**, vào thẳng game theo ID hoặc link.
- Trạng thái từng acc: đang chơi game nào, đã thoát, hết phiên, bị khóa hoặc cần xác minh.
- Nhóm, ghi chú, game hoặc server riêng cho từng acc; mở hoặc đóng cả nhóm.
- **Tự vào lại** khi Roblox sập, tối đa 3 lần trong 30 phút.

### 🪟 Cửa sổ và ô lưới

- Mỗi tài khoản nhớ ô của mình.
- Nút **↻** đổi chỗ hai cửa sổ.
- Bấm đúp thanh tiêu đề để phóng to một ô.
- `Ctrl + 1` đến `Ctrl + 9` chuyển ô.
- **Âm theo ô:** chỉ ô đang rê chuột có tiếng.
- **Chụp** ảnh từng ô vào `Pictures\RobloxHub`.

### 📊 Theo dõi

- RAM và CPU của từng cửa sổ.
- **Tiết kiệm:** hạ ưu tiên các cửa sổ không dùng.
- Thông báo khay khi acc bị văng, sập, hết phiên hoặc bị khóa.

### 🔒 Riêng tư và ổn định

- **Ẩn danh:** che tên và avatar trong hub (không che trong khung hình Roblox).
- Chỉ một hub chạy tại một thời điểm.

## 🔄 Thay đổi

- Nút **+ Mở Roblox** được thay bằng **+ Thêm tài khoản**. Bạn vẫn mở Roblox như bình thường được.
- Đang ở app khác mà rê chuột vào hub thì hub không tự giành focus.

## 🐛 Sửa lỗi

- Shift lock: hub ngừng giành chuột khi game khóa chuột, và hiện hình khóa giữa ô.
- Di nhanh giữa hai cửa sổ không còn chớp con trỏ thật.
- Nhả chuột ảo khi bấm Alt+Tab hoặc phím Windows.
- Ô **Lọc dòng** và các ô nhập hiển thị đúng theo chủ đề.
- Nhật ký quá 1 MB được chuyển sang file `.old`.

## ⚠️ Lưu ý

- Âm theo ô, phóng to ô, phím tắt, chụp ảnh, thông báo khay, Ẩn danh và chỉ chạy một hub **chưa được kiểm thử trên Windows**. Gặp lỗi hãy mở Issue kèm `roblox-hub.log`.
- Quản lý tài khoản không phải cách Roblox hỗ trợ chính thức và có thể có rủi ro cho tài khoản.

## 📦 Tải về

Tải file `.zip` (khuyên dùng) hoặc `.exe` ở mục **Assets**. Kiểm tra file bằng `SHA256SUMS.txt`.
