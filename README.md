<p align="center">
  <img src="assets/Banner.png" alt="Roblox Hub" width="320">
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

**Server và game**

- **Tìm server đủ chỗ:** **⋯ → Tìm server đủ chỗ cho các acc đang hiện**. Muốn chọn vài acc thì lọc bằng nhóm hoặc ô tìm trước.
- **Game yêu thích:** bấm ảnh game để thêm, chọn hoặc bỏ game.
- **Server vừa chơi:** **⋯ → Server vừa chơi** giữ 10 server gần nhất hub đã thấy. Chọn một server, còn mở thì bấm **Join** ở thẻ tài khoản. Server riêng không kiểm tra được.

**Điện thoại Android** (mới viết, chưa thử trên máy thật)

- Xem tài khoản nào đang mở, ở ô nào, đang chơi gì, bao lâu, RAM và CPU. Báo khi bị văng, sập, hết phiên hoặc bị khóa.
- Trên máy tính: **Cài đặt → Bảo mật → Điện thoại Android** (cần mã PIN). Trên điện thoại nhập **Mã hub** và PIN, rồi bấm **Có** trên máy tính.
- Muốn điều khiển từ điện thoại (công tắc, chủ đề, hiệu ứng, mở/đóng Roblox, xóa tài khoản): bật thêm **Cho điện thoại điều khiển** trong cùng trang.
- Cùng Wi-Fi thì app tự tìm máy. Qua Tailscale thì nhập thêm địa chỉ `100.x.y.z` của máy tính.
- Khi Windows hỏi tường lửa, chỉ cho phép mạng riêng (Private). Cổng dùng: TCP 47800, UDP 47801.
- Cookie và mật khẩu không gửi sang điện thoại. Kết nối mã hóa TLS, chỉ nhận từ mạng nội bộ và Tailscale.
- File APK: tab **Actions → Android APK**, hoặc chạy `android/build.sh`.

**Sao lưu tài khoản**

- **Cài đặt → Bảo mật → Sao lưu tài khoản:** file `.rhbackup` mã hóa bằng mật khẩu (ít nhất 10 ký tự), kèm nhóm và ghi chú. **Khôi phục tài khoản** để đọc lại trên máy khác.
- Ai có file và mật khẩu là vào được các tài khoản. Không gửi cho ai.

**Máy đỡ lag**

- **FPS từng acc:** nút **FPS** trên mỗi thẻ, tới "Không giới hạn", kèm mức đồ họa: theo Roblox, cân bằng, siêu nhẹ. Áp dụng khi mở cửa sổ. Các cửa sổ mở bằng Roblox dùng chung một mức, có tác dụng khi mở bằng nút **Mở Roblox**.
- **⋯ → Mở giãn cách:** đợi acc trước vào game (tối đa 90 giây) rồi mới mở acc sau. Khi có acc đặt FPS riêng, hub luôn mở lần lượt.
- Hub sửa `FramerateCap` và mức đồ họa trong `GlobalBasicSettings_13.xml` của Roblox, và trả lại khi thoát hub hoặc khi mọi thẻ về "Theo Roblox".
- **⋯ → Renderer:** Tự động, DirectX 11 hoặc Vulkan, dùng chung cho mọi acc.
- Cân bằng và siêu nhẹ ghi FastFlags vào `ClientSettings\ClientAppSettings.json` của Roblox (chỉ cờ trong danh sách Roblox cho phép). File cũ được cất và trả lại khi thoát hub.

**Khác**

- Nhật ký (`>_`) có lọc, chép, xóa.
- Chạy nền ở khay hệ thống, thông báo khi acc bị văng, sập, hết phiên hoặc bị khóa.
- Chỉ một hub chạy tại một thời điểm. Mở bản mới hơn thì bản cũ tự nhường chỗ (bản phát hành quá cũ cần tự thoát ở khay).
- Chủ đề: Theo hệ thống, Tối, Sáng, One Dark Pro.

> Âm theo ô, phóng to ô, phím tắt, chụp ảnh, thông báo khay, Ẩn danh và chỉ chạy một hub, game yêu thích và lịch sử server mới được biên dịch, chưa kiểm thử trên Windows.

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

## Ký số bản phát hành (quản trị viên dự án)

### Android

1. Trên Windows có JDK, chạy `powershell -ExecutionPolicy Bypass -File android/create-keystore.ps1`.
2. Chọn mật khẩu mạnh tại lời nhắc của `keytool`; lưu riêng file `robloxhub-release.jks`, mật khẩu keystore và mật khẩu key. Không commit hoặc gửi file/mật khẩu.
3. Sao lưu JKS ở ít nhất hai nơi an toàn. Mất khóa đồng nghĩa không thể cập nhật APK đã ký bằng khóa đó.
4. Tạo GitHub Actions secrets: `ANDROID_KEYSTORE_B64` (Base64 một dòng của JKS), `ANDROID_KEYSTORE_PASS`, `ANDROID_KEY_PASS`.
   Tạo Base64 trên PowerShell: `[Convert]::ToBase64String([IO.File]::ReadAllBytes('DUONG_DAN\robloxhub-release.jks')) | Set-Clipboard`.
5. Chạy Actions → Android APK. Workflow sẽ dừng nếu thiếu secrets; không còn tự sinh khóa tạm.

### Windows Authenticode

Cần chứng thư Code Signing dành cho Windows từ CA đáng tin cậy (PFX có private key hoặc thiết bị ký được CA hỗ trợ). Không dùng keystore Android.
Tạo GitHub Actions secrets `WINDOWS_PFX_B64` (Base64 PFX) và `WINDOWS_PFX_PASS`. Chỉ người quản trị được phép quản lý secrets.
Workflow Release sẽ ký EXE và bộ cài Inno Setup bằng SHA-256 và RFC3161 timestamp trước khi đóng gói ZIP/đăng Release. ZIP không được Authenticode ký trực tiếp; EXE bên trong đã được ký.

Bộ cài được tạo bằng Inno Setup từ `installer/RobloxHub.iss`. Đây là installer mới bổ sung; dự án trước đó chỉ phát hành EXE portable và ZIP.
