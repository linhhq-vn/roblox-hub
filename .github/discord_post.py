"""Đăng bản phát hành mới của Roblox Hub lên Discord, kèm nút tải xuống."""
import json, os, sys, urllib.error, urllib.request
from datetime import datetime, timedelta, timezone

REPO = os.getenv("GITHUB_REPOSITORY", "linhhq-vn/roblox-hub")
UA = "RobloxHub-Release-Poster/1.0"


def request(url, data=None, headers=None):
    req = urllib.request.Request(url, data=data, headers={"User-Agent": UA, **(headers or {})})
    try:
        with urllib.request.urlopen(req, timeout=30) as res:
            return json.load(res)
    except urllib.error.HTTPError as e:
        sys.exit(f"Loi HTTP {e.code}: {e.read().decode(errors='replace')}")


def button(label, url):
    return {"type": 2, "style": 5, "label": label, "url": url}


LOGOS = {"noel": "BannerNoel.png", "tet": "BannerTet.png", "he": "BannerSummer.png",
         "trungthu": "BannerTrungThu.png", "halloween": "BannerHalloween.png"}


def season_logo(today=None):
    """Chon logo theo assets/lich.txt, giong cach Hub doi logo (gio Viet Nam)."""
    today = today or datetime.now(timezone(timedelta(hours=7))).date()
    with open("assets/lich.txt", encoding="utf-8-sig") as f:
        for line in f:
            words = line.split()
            if len(words) < 3 or words[0] not in LOGOS:
                continue
            start, end = words[1], words[2]
            now = today.strftime("%Y-%m-%d" if len(start) > 5 else "%m-%d")
            # start > end: dot vat qua nam moi (Noel)
            inside = start <= now <= end if start <= end else now >= start or now <= end
            if inside:
                return LOGOS[words[0]]
    return "logo.png"


def build_message(release, notes, role_id=""):
    tag = release["tag_name"]
    assets = {a["name"]: a["browser_download_url"] for a in release["assets"]}
    find = lambda test: next((url for name, url in assets.items() if test(name)), None)
    setup = find(lambda n: "Setup" in n and n.endswith(".exe"))
    apk = find(lambda n: n.endswith(".apk"))

    buttons = []
    if setup:
        buttons.append(button("Tải cho Windows", setup))
    if apk:
        buttons.append(button("Tải cho Android", apk))
    buttons.append(button("Xem trên GitHub", release["html_url"]))

    if len(notes) > 3000:
        notes = notes[:3000].rsplit("\n", 1)[0] + "\n..."

    text = lambda content: {"type": 10, "content": content}
    body = [
        {"type": 12, "items": [{"media": {"url":
            f"https://raw.githubusercontent.com/{REPO}/HEAD/assets/{season_logo()}"}}]},
        text(f"## 🟢 Roblox Hub {tag}\nĐã có bản mới!"),
        {"type": 14},
        text(f"**Nhật ký thay đổi:**\n```diff\n{notes}\n```"),
        {"type": 14},
        {"type": 1, "components": buttons},
    ]
    top = [text(f"<@&{role_id}>")] if role_id else []
    return {
        "flags": 32768,  # Components V2
        "username": "RobloxHub Update",
        "components": top + [{"type": 17, "accent_color": 0x368145, "components": body}],
        "allowed_mentions": {"roles": [role_id] if role_id else []},
    }


def main():
    webhook = os.getenv("DISCORD_WEBHOOK")
    if not webhook:
        sys.exit("Thieu bien DISCORD_WEBHOOK")
    tag = sys.argv[1] if len(sys.argv) > 1 else None
    api = f"https://api.github.com/repos/{REPO}/releases/" + (f"tags/{tag}" if tag else "latest")
    token = os.getenv("GITHUB_TOKEN")
    release = request(api, headers={"Authorization": f"Bearer {token}"} if token else None)
    path = "DISCORD_NOTES.txt" if os.path.exists("DISCORD_NOTES.txt") else "DISCORD_NOTES.md"
    with open(path, encoding="utf-8-sig") as f:
        notes = f.read().strip()
    message = build_message(release, notes, os.getenv("DISCORD_ROLE_ID", ""))
    sep = "&" if "?" in webhook else "?"
    request(f"{webhook}{sep}with_components=true&wait=true",
            data=json.dumps(message).encode(),
            headers={"Content-Type": "application/json"})
    print("Da dang len Discord:", release["tag_name"])


if __name__ == "__main__":
    main()