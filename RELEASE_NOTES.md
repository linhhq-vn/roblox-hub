# RobloxHub — Ghi chú phát hành

## 🎉 Bản cập nhật: kéo thả linh hoạt, tùy chỉnh FPS/đồ họa và cải thiện độ mượt

> [!IMPORTANT]
> **Hệ điều hành hỗ trợ**
>
> - 🖥️ Windows 10 và Windows 11 (64-bit) trở lên. Không hỗ trợ Windows 7, 8, 8.1 hay Windows 32-bit.
> - 📱 Android 6.0 (API 23) trở lên.
>
> **Phạm vi bản phát hành**
>
> - Nội dung dưới đây mô tả những gì có trong mã nguồn của ZIP phát hành được đối chiếu.
> - Bản ZIP này chưa bao gồm phần chuyển giao giao diện sang GPUI đang có trong thư mục phát triển `D:\RobloxHub` (`src/gpui_vo.rs`, `src/thanh.rs` và các dependency GPUI).
> - Phần GPUI trên máy phát triển không được xem là tính năng đã phát hành hoặc đã kiểm thử trong bản ZIP này.

### 🎮 Quản lý cửa sổ Roblox

- **Kéo thả để đổi vị trí các ô Roblox** trực tiếp bằng thanh tiêu đề. Các ô khác tự trượt để nhường chỗ; có thể kéo ô đang chơi sang một ô trống.
- Hiệu ứng kéo thả có khung xem trước, giúp dễ nhận biết vị trí mới trước khi thả.
- Trong bảng **Tài khoản**, có thể kéo thả để sắp xếp lại thẻ tài khoản.
- Hỗ trợ kéo thẻ sang nhóm khác và thả vào giữa thẻ để gom nhóm; thẻ trong khu vực **Mở bằng Roblox** cũng có thể sắp xếp riêng.
- Bổ sung thanh cuộn cho danh sách tài khoản; thao tác cuộn và kéo được tối ưu để hạn chế vẽ lại toàn bộ nội dung liên tục.

### ⚙️ FPS và đồ họa

- Thêm mục **FPS và đồ họa** trên thẻ tài khoản và trong menu của cửa sổ Roblox mở bằng Roblox.
- Có thể đặt giới hạn FPS chung hoặc riêng cho từng tài khoản: mặc định, 15, 30, 60, 120, 144, 240 hoặc không giới hạn.
- Có tùy chọn **đồ họa thấp** để giảm tải khi chơi.
- Hỗ trợ mở Roblox lần lượt theo cấu hình đã đặt, giúp tránh khởi chạy nhiều cửa sổ cùng lúc.
- Cấu hình FPS/đồ họa được áp dụng khi Roblox khởi động. Nếu cửa sổ game đang chạy, hãy đóng rồi mở lại để nhận cấu hình mới.

### 🚀 Tối ưu hiệu năng và độ trễ

- Giảm công việc lặp lại khi rê chuột: danh sách tài khoản được lưu cache và chỉ đọc lại khi dữ liệu thay đổi.
- Tối ưu thao tác kéo thẻ, kéo ô Roblox và hiệu ứng tuyết; tái sử dụng vùng nhớ/bitmap thay vì liên tục tạo tài nguyên vẽ mới.
- Hiệu ứng tuyết tự nhường thời gian cho thao tác chuột và kéo thả; khi một nhịp vẽ nặng, hiệu ứng tự nghỉ bù để hạn chế ảnh hưởng đến giao diện.
- Bổ sung đo thời gian xử lý các tác vụ giao diện và độ trễ chuột/phím. Khi phát hiện điểm chậm, RobloxHub ghi thống kê gộp vào `roblox-hub.log` theo chu kỳ.
- Một số thao tác quản lý tiến trình và cập nhật giao diện được đo riêng để hỗ trợ tìm nguyên nhân gây khựng.

### 🖱️ Con trỏ và thao tác cửa sổ

- Cải thiện xử lý con trỏ khi dùng chuột ảo với Roblox: ưu tiên bộ con trỏ người dùng đã cài trong Windows, hỗ trợ con trỏ tùy chỉnh và giữ hình con trỏ nhất quán hơn.
- Cải thiện việc chuyển đổi giữa RobloxHub, cửa sổ Roblox và ứng dụng khác; bổ sung xử lý để Alt+Tab có thể chuyển sang ứng dụng khác khi Roblox đang giữ focus.
- Trong lúc kéo thẻ hoặc kéo ô Roblox, hiệu ứng tuyết tạm nhường hoạt động để thao tác được ưu tiên.

### 👤 Tài khoản và thông tin game

- Cải thiện cách lấy tên game Roblox: nếu API trả về tên không khả dụng, ứng dụng thử dùng tên đã biết hoặc truy vấn bằng phiên của tài khoản đã lưu.
- Tối ưu đọc danh sách tài khoản để tránh đọc file lặp đi lặp lại trong các thao tác giao diện thường xuyên.

### 📱 Android và quy trình phát hành

- Bổ sung hiệu ứng tuyết rơi và dây đèn Noel trên giao diện Android; lớp trang trí không chặn thao tác chạm.
- Bổ sung GitHub Actions để build APK Android khi có thay đổi liên quan hoặc khi chạy workflow thủ công.
- Workflow kiểm tra các secret ký APK, tự tính phiên bản tiếp theo từ Git tag và tạo APK đã ký dưới dạng artifact.
- APK phát hành cần cấu hình các secret ký Android trong GitHub repository.

### 🎨 Chủ đề và trang trí theo mùa

- Hỗ trợ hiệu ứng và chủ đề Mùa hè, Trung Thu, Halloween, Noel và Tết.
- Trang trí góc các ô game, thanh trên, sidebar, nhật ký và menu khay theo mùa; Noel có tuyết đọng trên mép, Tết có bánh chưng rơi.
- Chủ đề mùa chỉ xuất hiện trong đúng mùa. Khi chọn **Theo hệ thống**, RobloxHub tự chuyển màu theo mùa hiện tại.
- Lời chúc năm mới hiển thị trên thanh trên trong khoảng thời gian Tết; lịch Tết và Trung Thu có dữ liệu đến năm 2050.
- Trên Android, giao diện có thể đổi theo mùa; khi chưa kết nối, ứng dụng dùng màu theo mùa hoặc theo chế độ sáng/tối của thiết bị.

### 🧾 Nhật ký và giao diện

- Tab **Thao tác** trong nhật ký hiển thị các sự kiện như menu khay, mở/hiện hub và thông tin đo độ trễ; tab **Tất cả** không trộn các dòng thao tác này vào danh sách sự kiện thông thường.
- Cải thiện hiển thị menu và hộp thoại khi cửa sổ RobloxHub bị thu hẹp để chữ không bị co nhỏ ngoài ý muốn.

### 📦 Tải về

| Thiết bị              | File                                      | Yêu cầu              |
| --------------------- | ----------------------------------------- | -------------------- |
| Windows (khuyên dùng) | `RobloxHub-Setup-…-windows-x64.exe`       | Windows 10/11 64-bit |
| Windows (không cài)   | `RobloxHub-…-windows-x64.exe` hoặc `.zip` | Windows 10/11 64-bit |
| Điện thoại            | `RobloxHubRemote-….apk`                   | Android 6.0 trở lên  |

> Nên thử các thay đổi về kéo thả, chuột ảo và hiệu ứng Android trên thiết bị thực tế trước khi sử dụng lâu dài.
