param(
  [string]$Keystore = "$env:USERPROFILE\RobloxHub\robloxhub-release.jks",
  [string]$Alias = "robloxhub"
)
$ErrorActionPreference = 'Stop'
if (Test-Path $Keystore) { throw "Keystore đã tồn tại; không ghi đè: $Keystore" }
$parent = Split-Path -Parent $Keystore
New-Item -ItemType Directory -Force -Path $parent | Out-Null
Write-Host "Tạo khóa Android tại: $Keystore"
Write-Host "Hãy đặt mật khẩu mạnh và lưu ngoại tuyến. Không gửi mật khẩu cho ai."
& keytool -genkeypair -v -keystore $Keystore -storetype JKS -alias $Alias `
  -keyalg RSA -keysize 3072 -validity 10000 -dname "CN=Roblox Hub, OU=Release, O=Roblox Hub" `
  -ext "KU=digitalSignature" -ext "EKU=codeSigning"
if ($LASTEXITCODE -ne 0) { throw "keytool thất bại" }
Write-Host "\nFingerprint chứng thư (lưu lại để đối chiếu):"
& keytool -list -v -keystore $Keystore -alias $Alias
if ($LASTEXITCODE -ne 0) { throw "Không đọc được keystore vừa tạo" }
Write-Warning "Sao lưu file JKS vào ít nhất 2 nơi an toàn. Không commit file này lên Git."
