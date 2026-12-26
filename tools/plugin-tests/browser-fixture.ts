// A home folder with made-up browsers in it: Chrome with two profiles, Flatpak Brave, Firefox, Safari.
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";

export function browserHome(home: string, mac: boolean) {
    const put = (path: string, text: string) => { mkdirSync(dirname(`${home}/${path}`), { recursive: true }); writeFileSync(`${home}/${path}`, text); };
    const sql = (path: string, text: string) => {
        mkdirSync(dirname(`${home}/${path}`), { recursive: true });
        const r = Bun.spawnSync(["sqlite3", `${home}/${path}`], { stdin: new Blob([text]) });
        if (r.exitCode) throw new Error(r.stderr.toString());
    };
    const url = (name: string, link: string) => ({ type: "url", name, url: link });
    const chrome = mac ? "Library/Application Support/Google/Chrome" : ".config/google-chrome";
    const chromeTime = (iso: string) => (Date.parse(iso) + 11644473600000) * 1000;
    const history = (rows: [string, string, string][]) => `CREATE TABLE urls(id INTEGER PRIMARY KEY, url TEXT, title TEXT, visit_count INTEGER, last_visit_time INTEGER, hidden INTEGER DEFAULT 0);${rows.map(([t, u, at]) => `INSERT INTO urls(url,title,visit_count,last_visit_time) VALUES('${u}','${t.replace(/'/g, "''")}',1,${chromeTime(at)});`).join("")}`;
    put(`${chrome}/Local State`, JSON.stringify({ profile: { info_cache: { Default: { name: "Work" }, "Profile 1": { name: "Home" } } } }));
    put(`${chrome}/Default/Bookmarks`, JSON.stringify({ roots: { bookmark_bar: { type: "folder", name: "Bookmarks bar", children: [url("Blood Language", "https://github.com/anomalyco/blood"), { type: "folder", name: "Docs", children: [{ type: "folder", name: "Web", children: [url("MDN Web Docs", "https://developer.mozilla.org/")] }, url("Bookmarklet", "javascript:alert(1)")] }] }, other: { type: "folder", name: "Other", children: [url("It's 100% \"fine\"", "https://example.com/a_b")] } } }));
    sql(`${chrome}/Default/History`, history([["Release notes", "https://example.com/release", "2026-12-23T10:00:00Z"], ["100% done; it's", "https://example.com/done", "2026-12-20T10:00:00Z"]]));
    put(`${chrome}/Profile 1/Bookmarks`, JSON.stringify({ roots: { bookmark_bar: { type: "folder", children: [url("Recipes", "https://cooking.example/")] } } }));
    const ardia = mac ? "Library/Application Support/com.ardia.browser" : ".local/share/ardia-gpui";
    put(`${mac ? `${ardia}/Chromium` : ".config/ardia"}/Default/Bookmarks`, JSON.stringify({ roots: { other: { type: "folder", children: [] } } }));
    put(`${ardia}/bookmarks-cache.json`, JSON.stringify({ version: 1, trees: { Default: [{ kind: "folder", title: "Kept", children: [{ kind: "url", title: "Ardia page", url: "https://ardia.example/" }, { kind: "url", title: "Not a page", url: "javascript:1" }] }], Other: [{ kind: "url", title: "Another profile's", url: "https://no.example/" }] } }));
    put(`${chrome}/System Profile/Bookmarks`, "{}");
    if (!mac) put(".var/app/com.brave.Browser/config/BraveSoftware/Brave-Browser/Default/Bookmarks", JSON.stringify({ roots: { other: { type: "folder", children: [url("Flatpak page", "https://flathub.org/")] } } }));
    const firefox = mac ? "Library/Application Support/Firefox/Profiles" : ".mozilla/firefox";
    sql(`${firefox}/ab12.default-release/places.sqlite`, `CREATE TABLE moz_places(id INTEGER PRIMARY KEY, url TEXT, title TEXT, hidden INTEGER DEFAULT 0, last_visit_date INTEGER);
CREATE TABLE moz_bookmarks(id INTEGER PRIMARY KEY, type INTEGER, fk INTEGER, parent INTEGER, title TEXT, dateAdded INTEGER, guid TEXT);
INSERT INTO moz_places VALUES(1,'https://www.mozilla.org/','Mozilla',0,${Date.parse("2026-12-24T09:00:00Z") * 1000}),(2,'https://news.example/',NULL,0,NULL),(3,'place:sort=8','',0,NULL),(4,'https://example.com/release','Release notes',0,${Date.parse("2026-12-01T09:00:00Z") * 1000});
INSERT INTO moz_bookmarks VALUES(1,2,NULL,0,'',1,'root________'),(3,2,NULL,1,'toolbar',1,'toolbar_____'),(4,2,NULL,1,'tags',1,'tags________'),(5,2,NULL,4,'atag',1,'aaaaaaaaaaaa'),(6,2,NULL,3,'Reading',1,'bbbbbbbbbbbb'),
(7,1,1,3,'Mozilla',5,'c'),(8,1,2,6,'News',6,'d'),(9,1,3,3,'Recent',7,'e'),(10,1,1,5,NULL,8,'f');`);
    if (mac) {
        put("Library/Safari/Bookmarks.plist", `<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>Children</key><array>
<dict><key>Title</key><string>History</string><key>WebBookmarkType</key><string>WebBookmarkTypeProxy</string></dict>
<dict><key>Children</key><array><dict><key>URIDictionary</key><dict><key>title</key><string>Tom &amp; Jerry</string></dict><key>URLString</key><string>https://tj.example/?a=1&amp;b=2</string><key>WebBookmarkType</key><string>WebBookmarkTypeLeaf</string><key>Sync</key><dict><key>Data</key><data>AAEC</data></dict></dict>
<dict><key>Children</key><array/><key>Title</key><string>Empty</string><key>WebBookmarkType</key><string>WebBookmarkTypeList</string></dict></array><key>Title</key><string>BookmarksBar</string><key>WebBookmarkType</key><string>WebBookmarkTypeList</string></dict>
<dict><key>Children</key><array><dict><key>URIDictionary</key><dict><key>title</key><string>Later</string></dict><key>URLString</key><string>https://later.example/</string><key>WebBookmarkType</key><string>WebBookmarkTypeLeaf</string></dict></array><key>Title</key><string>com.apple.ReadingList</string><key>WebBookmarkType</key><string>WebBookmarkTypeList</string></dict>
</array></dict></plist>`);
        sql("Library/Safari/History.db", `CREATE TABLE history_items(id INTEGER PRIMARY KEY, url TEXT); CREATE TABLE history_visits(id INTEGER PRIMARY KEY, history_item INTEGER, visit_time REAL, title TEXT);
INSERT INTO history_items VALUES(1,'https://apple.example/'); INSERT INTO history_visits VALUES(1,1,${Date.parse("2026-12-22T09:00:00Z") / 1000 - 978307200},'Apple'),(2,1,${Date.parse("2026-12-24T08:00:00Z") / 1000 - 978307200},'Apple');`);
    }
}
