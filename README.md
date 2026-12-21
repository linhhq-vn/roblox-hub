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

- **Nhiều Roblox cùng lúc:** hub giữ khóa `ROBLOX_singletonMutex` để Roblox cho phép mở nhiều cửa sổ.
- **Gộp vào một cửa sổ:** các cửa sổ Roblox được đặt vào từng ô của hub. Kiểu **Neo** giữ cửa sổ Roblox là cửa sổ riêng nhưng đặt đúng vị trí ô, nên chuột và phím vẫn hoạt động như bình thường.
- **Lưới linh hoạt:** Auto, 1×1, 2×1, 2×2, 3×2, 3×3. Có hơn 9 cửa sổ thì hub tự chia thêm ô.
  - 3 cửa sổ trong lưới 2×2 xếp tam giác ngược (2 trên, 1 giữa dưới).
  - 2 cửa sổ trong lưới 2×2 nằm giữa, cùng cỡ ô.
  - Nút lưới nhỏ hơn số cửa sổ đang mở sẽ bị khóa (trừ 3×3).
- **Render 1920×1080:** cho game vẽ ở 1920×1080 rồi thu nhỏ vào ô, nên giao diện trong game co theo tỉ lệ thay vì to quá khổ trong cửa sổ nhỏ.
- **Chuột ảo:** cần bật khi dùng Render để bấm được chuột. Hub tự vẽ con trỏ giả (dùng hình con trỏ bạn đã cài) và ẩn con trỏ thật. Tự nhả chuột khi bạn Alt+Tab sang app khác.
- **Hover:** phím bấm được gửi tới ô mà con trỏ chuột đang đứng trong đó.
- **Chủ đề:** Tối (One Dark Pro), Sáng (One Light) hoặc theo hệ thống. Lựa chọn được nhớ lại ở lần mở sau.

## Tải về

Vào trang [Releases](../../releases/latest) và tải một trong hai:

- `RobloxHub-vX.Y.Z-windows-x64.zip` (khuyên dùng), hoặc
- `RobloxHub-vX.Y.Z-windows-x64.exe` (chạy thẳng).

Mỗi bản có kèm `SHA256SUMS.txt` để kiểm tra file. Không cần cài đặt.

## Cách dùng

1. **Mở hub trước**, rồi mới mở Roblox. Nếu Roblox đã chạy từ trước thì hub không giữ được khóa, hãy thoát hết Roblox rồi mở lại.
2. Bấm **+ Mở Roblox** (hoặc tự mở Roblox như bình thường). Với **Tự nhúng: BẬT**, cửa sổ Roblox mới sẽ tự vào ô trống.
3. Chọn lưới ở thanh trên. Để Auto nếu muốn hub tự chọn.
4. Muốn giao diện game nhỏ lại theo ô: bật **Render: 1920×1080** và **Chuột ảo**.

| Nút                 | Tác dụng                                                           |
| ------------------- | ------------------------------------------------------------------ |
| **+ Mở Roblox**     | Mở thêm một cửa sổ Roblox                                          |
| **Tự nhúng**        | Bật/tắt việc tự đưa cửa sổ Roblox mới vào ô                        |
| **Trả hết ra**      | Trả mọi cửa sổ Roblox về cửa sổ riêng                              |
| **Render**          | Cho game vẽ 1920×1080 rồi thu nhỏ vào ô, hoặc vẽ theo kích thước ô |
| **Hover**           | Phím bấm đi vào ô đang rê chuột vào                                |
| **Chuột ảo**        | Con trỏ giả để dùng chuột trong chế độ Render                      |
| **Auto, 1×1 … 3×3** | Chọn lưới                                                          |
| **Chủ đề**          | Hệ thống, Sáng, Tối                                                |

## Giới hạn đã biết

- Chế độ Render cần **Chuột ảo** mới bấm được. Chuột ảo hiện chỉ có hình mũi tên, không đổi thành bàn tay hay chữ I.
- Màn hình nhỏ hơn 1920×1080: cửa sổ Roblox không nằm vừa trên màn hình nên chuột ảo có thể lệch.
- Kéo chuột phải để xoay camera và Shift lock đã được xử lý để đỡ rung, nhưng chưa kiểm chứng trên mọi máy.
- Chạy nhiều cửa sổ Roblox ở 1920×1080 tốn nhiều RAM và GPU. Nên đóng và mở lại cửa sổ chạy quá lâu.

## Tự build

Cần [Rust](https://rustup.rs) (bản stable, hỗ trợ edition 2024) và Windows, kèm Visual Studio Build Tools để nhúng icon.

```powershell
git clone https://github.com/linhhq-vn/roblox-hub.git
cd REPO
cargo run --release
```

File chạy nằm ở `target/release/roblox-hub.exe`. Nếu máy thiếu `rc.exe`, bản build vẫn chạy được, chỉ thiếu icon logo.
