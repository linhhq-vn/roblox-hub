<p align="center">
  <img src="assets/BannerNoel.png" alt="Roblox Hub">
</p>

# RobloxHub — Ghi chú phát hành

## 🎉 Bản cập nhật: giảm khựng khi quản lý Roblox, tùy chỉnh FPS/đồ họa và chặn Discord Overlay

### 🎮 Cửa sổ Roblox và độ ổn định

- Thay kiểm tra phản hồi bằng `IsWindow` và `IsHungAppWindow`, không gửi thông điệp đồng bộ để chờ Roblox.
- Chuyển thông báo kích hoạt cửa sổ sang `PostMessageW`; chỉ gửi khi cửa sổ Roblox còn phản hồi.
- Bổ sung luồng giấu sớm cửa sổ Roblox mới và cửa sổ chờ; cửa sổ không được nhúng sẽ được khôi phục, đồng thời nút taskbar được thêm lại khi hiện.
- Mỗi nhịp chỉ nhúng tối đa một cửa sổ Roblox đã phản hồi, tránh dồn nhiều thao tác vào cùng một lượt giao diện.
- Dùng `SWP_ASYNCWINDOWPOS` cho các thao tác đặt vị trí liên quan; `vm_follow` chỉ di chuyển cửa sổ khi tọa độ thực sự thay đổi.
- Tăng chu kỳ `TIMER_FOCUS` lên 80 ms và bỏ qua nhịp tái nhập khi lượt trước chưa hoàn tất.

### 🛡️ Discord In-Game Overlay

- Khi khởi động, RobloxHub kiểm tra cấu hình Discord trong AppData và LocalAppData. Nếu tìm thấy mục Roblox có `overlay: true`, hub đổi thành `false`; lỗi đọc/ghi được bỏ qua.
- Nhận diện cửa sổ overlay thuộc Discord, Discord PTB và Discord Canary; bỏ qua overlay khi xét ứng dụng foreground.
- Khi overlay xuất hiện, hub đặt `WS_EX_TRANSPARENT | WS_EX_NOACTIVATE`, ẩn cửa sổ và chuyển nó ra ngoài màn hình.

### ⚙️ FPS và đồ họa

- Bổ sung ba mức đồ họa: **Theo Roblox**, **Cân bằng** và **Siêu nhẹ**; có thể đặt chung hoặc riêng cho từng tài khoản.
- Hỗ trợ giới hạn FPS: theo Roblox, 15, 30, 60, 120, 144, 240 hoặc không giới hạn.
- Bổ sung lựa chọn renderer dùng chung: **Tự động**, **DirectX 11** hoặc **Vulkan**.
- Ghi cấu hình vào `GlobalBasicSettings_13.xml` và `ClientSettings\ClientAppSettings.json`; lưu bản gốc để khôi phục khi trả cấu hình về mặc định hoặc thoát hub.
- Bổ sung tùy chọn **Xóa vân bề mặt**: chuyển thư mục `textures` thành `textures_bak` và tạo thư mục rỗng; tắt tùy chọn sẽ trả thư mục đã sao lưu.
- Hỗ trợ mở Roblox lần lượt khi bật giãn cách hoặc khi các tài khoản có cấu hình riêng.

### 🖱️ Kéo thả và tài khoản

- Khi kéo ô Roblox, ô bị khối đang kéo che nhiều diện tích nhất được chọn làm đích; các ô trống cũng trượt theo thứ tự mới.
- Ảnh trang trí góc dưới của ô được đưa vào ảnh xem trước khi kéo để không bị mất trong lúc di chuyển.
- Cải thiện nhận diện tài khoản của các cửa sổ Roblox khi đăng xuất, đổi tài khoản hoặc mở nhiều cửa sổ trong cùng một lượt.
- Trong lúc cuộn sidebar, trì hoãn việc dựng lại danh sách để tránh làm mới toàn bộ thẻ liên tục.

### 🎨 Giao diện và trang trí theo mùa

- Bổ sung `src/day_den.rs`: GPUI vẽ dây trang trí theo mùa và icon Nhật ký/Cài đặt bằng đường nét.
- Dải trang trí được khoét tại vị trí cửa sổ con che phủ; hiệu ứng tạm nhường hoạt động khi đang kéo thẻ hoặc kéo ô.
- Đồng bộ hình trang trí góc của ô game khi cửa sổ hub di chuyển và khi kéo ô.

### 🧩 Phạm vi giao diện

- Giao diện hiện kết hợp GPUI và Win32/GDI. Dây trang trí và một số thành phần trên thanh trên dùng GPUI; sidebar và vùng ô vẫn còn phần vẽ Win32/GDI.
- Bản cập nhật này chưa phải là chuyển toàn bộ giao diện sang GPUI.
