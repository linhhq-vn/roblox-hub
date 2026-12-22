<p align="center">
  <img src="assets/logo.png" alt="Roblox Hub" width="320">
</p>

<h1 align="center">Roblox Hub</h1>

<p align="center">
  Trình quản lý nhiều cửa sổ Roblox trong một cửa sổ duy nhất, viết bằng Rust cho Windows.
</p>

<p align="center">
  <a href="../../releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/linhhq-vn/roblox-hub?label=T%E1%BA%A3i%20b%E1%BA%A3n%20m%E1%BB%9Bi%20nh%E1%BA%A5t"></a>
  <img alt="Windows" src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024-orange">
</p>

## Tính năng

**Cửa sổ và lưới**

- Mở nhiều Roblox cùng lúc và tự đưa vào ô. Lưới Auto, 1×1, 2×1, 2×2, 3×2, 3×3.
- Mỗi tài khoản nhớ ô của mình. Nút **↻** đổi chỗ hai cửa sổ, **Tách** đưa ra ngoài, **✕** đóng.
- Bấm đúp thanh tiêu đề ô để phóng to, bấm đúp lần nữa để thu về.
- `Ctrl + 1` đến `Ctrl + 9` chuyển ô.
- **Render** (Theo ô, 1280×720, 1920×1080) và **Chuột ảo**.
- **Hover:** ô đang rê chuột vào nhận phím. **Âm theo ô:** chỉ ô đó có tiếng.
- **Chụp:** lưu PNG vào `Pictures\RobloxHub\<tên tài khoản>`.

**Tài khoản** (nút **Tài khoản**)

- Thêm tài khoản bằng cách đăng nhập trên trang Roblox. Cookie mã hóa bằng DPAPI, lưu ở `%APPDATA%\RobloxHub\accounts.dat`.
- Trạng thái từng acc, nhóm, ghi chú, game hoặc server riêng, mở hoặc đóng cả nhóm.
- **Tiết kiệm** (hạ ưu tiên cửa sổ không dùng, hiện RAM và CPU), **Tự vào lại** (tối đa 3 lần trong 30 phút), **Ẩn danh** (che tên và avatar trong hub, không che trong khung hình Roblox).

**Khác**

- Nhật ký (`>_`) có lọc, chép, xóa.
- Chạy nền ở khay hệ thống, thông báo khi acc bị văng, sập, hết phiên hoặc bị khóa.
- Chỉ một hub chạy tại một thời điểm. Mở bản mới hơn thì bản cũ tự nhường chỗ (bản phát hành quá cũ cần tự thoát ở khay).
- Chủ đề: Theo hệ thống, Tối, Sáng, One Dark Pro.

> Âm theo ô, phóng to ô, phím tắt, chụp ảnh, thông báo khay, Ẩn danh và chỉ chạy một hub mới được biên dịch, chưa kiểm thử trên Windows.

## Tải về

Vào trang [Releases](../../releases/latest) và tải một trong hai:

- `RobloxHub-vX.Y.Z-windows-x64.zip` (khuyên dùng), hoặc
- `RobloxHub-vX.Y.Z-windows-x64.exe` (chạy thẳng).

Mỗi bản có kèm `SHA256SUMS.txt` để kiểm tra file. Không cần cài đặt.

## Cách dùng

1. **Mở hub trước**, rồi mới mở Roblox. Nếu Roblox đã chạy sẵn, thoát hết rồi mở lại.
2. Bấm **+ Thêm tài khoản** và đăng nhập.
3. Nhập ID hoặc link game (không bắt buộc), rồi bấm **Mở** ở thẻ tài khoản hoặc **Mở tất cả**.
4. Chọn lưới, hoặc để **Auto**.

Lưu ý:

- Đừng bấm **Đăng xuất** trong Roblox hay trên web với acc đã lưu, cookie sẽ mất hiệu lực.
- Không gửi `accounts.dat`, cookie hay liên kết `roblox-player:` cho ai. Ghi chú trong `notes.tsv` không được mã hóa.
- Đây không phải cách Roblox hỗ trợ chính thức và có thể có rủi ro cho tài khoản.

## Giới hạn đã biết

- Chế độ Render cần **Chuột ảo** mới bấm được. Chuột ảo hiện chỉ có hình mũi tên, không đổi thành bàn tay hay chữ I.
- Màn hình nhỏ hơn 1920×1080: cửa sổ Roblox không nằm vừa trên màn hình nên chuột ảo có thể lệch.
- Kéo chuột phải để xoay camera và Shift lock đã được xử lý để đỡ rung, nhưng chưa kiểm chứng trên mọi máy.
- Chạy nhiều cửa sổ Roblox ở 1920×1080 tốn nhiều RAM và GPU. Nên đóng và mở lại cửa sổ chạy quá lâu.

## Tự build

Cần [Rust](https://rustup.rs) (bản stable, hỗ trợ edition 2024) và Windows, kèm Visual Studio Build Tools để nhúng icon.

```powershell
git clone https://github.com/linhhq-vn/roblox-hub.git
cd roblox-hub
cargo run --release
```

File chạy nằm ở `target/release/roblox-hub.exe`. Nếu máy thiếu `rc.exe`, bản build vẫn chạy được, chỉ thiếu icon logo.
