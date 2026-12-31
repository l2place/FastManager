"""Dev-only UI smoke/screenshot pass against the mock preview server.

Usage: VITE_MOCK=1 npx vite --port 1420   (in one shell)
       python scripts/ui_smoke.py
Requires: playwright (python) + Chrome installed.
"""
import re
import sys
from pathlib import Path
from playwright.sync_api import sync_playwright

CHROME = r"C:\Program Files\Google\Chrome\Application\chrome.exe"
BASE = "http://localhost:1420"
OUT = Path(__file__).resolve().parent.parent / "docs" / "screenshots" / "workbench"
OUT.mkdir(parents=True, exist_ok=True)


def main():
    errors = []
    results = []
    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=CHROME, headless=True)
        ctx = browser.new_context(viewport={"width": 816, "height": 528}, device_scale_factor=1)
        page = ctx.new_page()
        page.on("console", lambda m: errors.append(f"console[{m.type}]: {m.text}") if m.type == "error" else None)
        page.on("pageerror", lambda e: errors.append(f"pageerror: {e}"))

        # â”€â”€ Home
        page.goto(BASE + "/#/home")
        page.wait_for_selector("text=Your downloads")
        page.wait_for_timeout(900)
        page.screenshot(path=str(OUT / "home.png"))
        results.append("home loaded")

        # â”€â”€ Add link via modal
        page.locator("aside").get_by_role("button", name="Add Download").click()
        page.wait_for_selector("#add-url")
        page.fill("#add-url", "https://releases.ubuntu.com/24.04.2/ubuntu-24.04.2-desktop-amd64.iso")
        page.get_by_role("button", name="Priority & options").click()
        page.wait_for_timeout(500)
        page.screenshot(path=str(OUT / "add-link.png"))
        page.locator("#add-url").press("Enter")
        page.wait_for_timeout(800)
        results.append("link download queued")

        # â”€â”€ Add torrent via modal
        page.locator("aside").get_by_role("button", name="Add Download").click()
        page.wait_for_selector("#add-url")
        page.get_by_role("button", name="Torrent / Magnet").click()
        page.wait_for_selector("#add-magnet")
        page.fill("#add-magnet", "magnet:?xt=urn:btih:8f3c1d9ab7e24c0fa5b6d1e9c3a27b4d6e8f0a1c&dn=sintel-sample")
        page.get_by_role("button", name="Add torrent").click()
        page.wait_for_selector("text=Torrents")
        page.wait_for_timeout(1000)
        results.append("torrent added via modal; view=" + page.evaluate("location.hash"))

        # â”€â”€ Torrents quick-add bar
        page.fill('input[aria-label="Magnet link"]', "magnet:?xt=urn:btih:c1a4e7f29b3d8065a2f4c7e1b9d3068a5f2c4e71&dn=quick-magnet")
        page.get_by_role("button", name="Add magnet").click()
        page.wait_for_timeout(900)
        page.screenshot(path=str(OUT / "torrents.png"))
        results.append("quick magnet added; torrents=" + str(page.locator("[data-torrent-id]").count()))

        # â”€â”€ Torrent inspector: peers/seeders + locate + Google Maps pin button
        page.locator("[data-torrent-id] button", has_text="sintel-4k-open-movie").first.click()
        page.wait_for_selector("text=Info hash")
        page.wait_for_timeout(400)
        loc = page.locator(".modal button", has_text="Locate IPs").first
        if loc.count() == 0:
            loc = page.locator(".modal button", has_text="Refresh locations").first
        if loc.count() > 0 and loc.is_enabled():
            loc.click()
            page.wait_for_timeout(800)
        body = page.locator(".modal > div.relative.flex-1")
        body.evaluate("el => el.scrollTo(0, 330)")
        page.wait_for_timeout(350)
        maps = page.locator(".modal button", has_text="Map")
        results.append(f"peer rows={page.locator('.modal [class*=grid-cols-]').count()} map buttons={maps.count()}")
        if maps.count() > 0:
            maps.first.click()
            page.wait_for_timeout(300)
        page.screenshot(path=str(OUT / "torrent-detail.png"))
        page.keyboard.press("Escape")
        page.wait_for_timeout(300)

        # â”€â”€ Downloads page: filters, priority control, bulk select
        page.locator("aside").get_by_role("button", name="Downloads").click()
        page.wait_for_selector("button:has-text('Downloading')")
        page.wait_for_timeout(700)
        page.screenshot(path=str(OUT / "downloads.png"))
        page.locator("main button").filter(has_text=re.compile(r"^Completed")).first.click()
        page.wait_for_timeout(400)
        completed_count = page.locator("[data-download-id]").count()
        page.locator("main button").filter(has_text=re.compile(r"^All")).first.click()
        page.wait_for_timeout(400)
        # Priority dropdown on first card
        prio = page.locator("[data-download-id] button[aria-label^='Priority']").first
        prio.click()
        page.wait_for_timeout(250)
        page.screenshot(path=str(OUT / "priority-menu.png"))
        page.get_by_role("menuitem").count()  # no-op, just ensure menu rendered
        page.locator(".menu .menu-item", has_text="High").first.click()
        page.wait_for_timeout(700)
        results.append(f"downloads rendered; completed filter={completed_count}; priority menu ok")

        # â”€â”€ Download detail + logs
        page.locator("[data-download-id] button", has_text="ubuntu-24.04.2").first.click()
        page.wait_for_selector("text=Source link")
        page.wait_for_timeout(300)
        page.screenshot(path=str(OUT / "download-detail.png"))
        page.get_by_role("button", name="Logs").click()
        page.wait_for_timeout(400)
        page.keyboard.press("Escape")
        page.wait_for_timeout(250)
        results.append("download detail + logs ok")

        # â”€â”€ Bulk select bar
        page.get_by_role("button", name="Select", exact=True).click()
        page.locator("[data-download-id] [role=checkbox]").nth(0).click()
        page.locator("[data-download-id] [role=checkbox]").nth(1).click()
        page.wait_for_timeout(300)
        results.append("bulk selected=" + page.locator("text=2 selected").count().__str__())
        page.get_by_role("button", name="Done", exact=True).click()

        # â”€â”€ Website page
        page.locator("aside").get_by_role("button", name="Website").click()
        page.wait_for_selector('input[aria-label="Website URL"]')
        page.fill('input[aria-label="Website URL"]', "https://example.com/downloads")
        page.get_by_role("button", name="Find files").click()
        page.wait_for_selector("text=files found", timeout=8000)
        page.wait_for_timeout(400)
        page.screenshot(path=str(OUT / "website.png"))
        page.get_by_role("button", name="Download (7)").click()
        page.wait_for_timeout(1100)
        results.append("website scan + bulk download; view=" + page.evaluate("location.hash"))

        # â”€â”€ Settings (3 tabs)
        page.locator("aside").get_by_role("button", name="Settings").click()
        page.wait_for_selector("text=Folders")
        page.wait_for_timeout(400)
        page.screenshot(path=str(OUT / "settings-general.png"), full_page=True)
        page.get_by_role("button", name="Download & Seed", exact=True).click()
        page.wait_for_timeout(400)
        page.screenshot(path=str(OUT / "settings-downloads.png"), full_page=True)
        page.get_by_role("button", name="Advanced", exact=True).click()
        page.wait_for_timeout(500)
        page.screenshot(path=str(OUT / "settings-advanced.png"), full_page=True)
        results.append("settings tabs ok")

        browser.close()

    print("\n".join("OK  " + r for r in results))
    if errors:
        print("\nERRORS:")
        print("\n".join(errors[:20]))
        sys.exit(1)
    print("\nNo console errors.")


if __name__ == "__main__":
    main()

