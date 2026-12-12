// Renders icon.svg to icon-1024.png with Playwright's Chromium (it draws the SVG filters the
// art uses: blurs and drop shadows). Then `python3 build.py` packs ../icon.icns from the PNG.
//   node apps/desktop/assets/icon/render.cjs
const { chromium } = require("playwright");
const path = require("node:path");

(async () => {
    const browser = await chromium.launch();
    const page = await browser.newPage({ viewport: { width: 1024, height: 1024 } });
    await page.goto("file://" + path.join(__dirname, "icon.svg"));
    await page.screenshot({ path: path.join(__dirname, "icon-1024.png"), omitBackground: true });
    await browser.close();
    console.log("wrote " + path.join(__dirname, "icon-1024.png"));
})();
