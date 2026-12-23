## ✨ Cập nhật mới: Cài đặt tập trung & theo dõi cửa sổ Roblox

> [!TIP]
> Bản này chỉ liệt kê phần thay đổi so với bản sao lưu trước — mọi cài đặt hiện có được giữ nguyên.

### ✨ Mới

- ⚙️ **Trang Cài đặt (`src/settings.rs`)**: Gom cấu hình vào 3 mục có icon (`Segoe MDL2 Assets`): **Chung**, **Giao diện** (Theo hệ thống, Sáng, Tối, One Dark Pro; độ rộng sidebar 380 / 420 / 460) và **Nhật ký**.

### 🔄 Thay đổi

- 🧭 **Sidebar & điều khiển (`src/sidebar.rs`, `src/main.rs`)**: Nâng độ rộng mặc định lên 380, bổ sung nhận diện cửa sổ Roblox mở ngoài và gọn cụm nút thao tác.
- 👁️ **Theo dõi Roblox (`src/roblox_watch.rs`)**: Mở rộng ghép log/PID và trạng thái phiên cửa sổ.
- 🔒 **Chạy đơn & cửa sổ (`src/single.rs`, `src/system_window.rs`)**: Tinh chỉnh kiểm soát phiên đơn lẻ và xử lý cửa sổ hệ thống.
