// Ready-made quicklinks, after Raycast's "Add from Library". `{query}` is what gets typed.

/** @typedef {{ name: string, link: string, keyword: string }} Ready */

/** @type {{ title: string, links: Ready[] }[]} */
const LIBRARY = [
    {
        title: "Search",
        links: [
            { name: "Google", link: "https://www.google.com/search?q={query}", keyword: "g" },
            { name: "DuckDuckGo", link: "https://duckduckgo.com/?q={query}", keyword: "ddg" },
            { name: "Brave Search", link: "https://search.brave.com/search?q={query}", keyword: "br" },
            { name: "Bing", link: "https://www.bing.com/search?q={query}", keyword: "bing" },
            { name: "Kagi", link: "https://kagi.com/search?q={query}", keyword: "kagi" },
            { name: "Google Images", link: "https://www.google.com/search?udm=2&q={query}", keyword: "img" },
            { name: "Wikipedia", link: "https://en.wikipedia.org/w/index.php?search={query}", keyword: "w" },
            { name: "Wolfram Alpha", link: "https://www.wolframalpha.com/input?i={query}", keyword: "wa" },
        ],
    },
    {
        title: "Ask",
        links: [
            { name: "ChatGPT", link: "https://chatgpt.com/?q={query}", keyword: "gpt" },
            { name: "Claude", link: "https://claude.ai/new?q={query}", keyword: "claude" },
            { name: "Perplexity", link: "https://www.perplexity.ai/search?q={query}", keyword: "pp" },
        ],
    },
    {
        title: "Translate",
        links: [
            { name: "Google Translate", link: 'https://translate.google.com/?op=translate&sl=auto&text={argument name="Text"}&tl={argument name="To" default="en"}', keyword: "tr" },
            { name: "DeepL", link: "https://www.deepl.com/translator#auto/en/{query}", keyword: "deepl" },
        ],
    },
    {
        title: "Places",
        links: [
            { name: "Google Maps", link: "https://www.google.com/maps/search/?api=1&query={query}", keyword: "maps" },
            { name: "Google Maps Directions", link: 'https://www.google.com/maps/dir/?api=1&destination={argument name="To"}&origin={argument name="From" default=""}', keyword: "dir" },
            { name: "Apple Maps", link: "https://maps.apple.com/?q={query}", keyword: "amaps" },
            { name: "OpenStreetMap", link: "https://www.openstreetmap.org/search?query={query}", keyword: "osm" },
        ],
    },
    {
        title: "Code",
        links: [
            { name: "GitHub", link: "https://github.com/search?type=repositories&q={query}", keyword: "gh" },
            { name: "GitHub Code", link: "https://github.com/search?type=code&q={query}", keyword: "ghc" },
            { name: "GitHub Repository", link: 'https://github.com/{argument name="Owner"}/{argument name="Repository"}', keyword: "repo" },
            { name: "npm", link: "https://www.npmjs.com/search?q={query}", keyword: "npm" },
            { name: "PyPI", link: "https://pypi.org/search/?q={query}", keyword: "pypi" },
            { name: "crates.io", link: "https://crates.io/search?q={query}", keyword: "crate" },
            { name: "Docker Hub", link: "https://hub.docker.com/search?q={query}", keyword: "docker" },
            { name: "MDN Web Docs", link: "https://developer.mozilla.org/en-US/search?q={query}", keyword: "mdn" },
            { name: "Stack Overflow", link: "https://stackoverflow.com/search?q={query}", keyword: "so" },
            { name: "Can I Use", link: "https://caniuse.com/?search={query}", keyword: "ciu" },
            { name: "Hacker News", link: "https://hn.algolia.com/?q={query}", keyword: "hn" },
        ],
    },
    {
        title: "Watch, Listen and Play",
        links: [
            { name: "YouTube", link: "https://www.youtube.com/results?search_query={query}", keyword: "yt" },
            { name: "Spotify", link: "https://open.spotify.com/search/{query}", keyword: "sp" },
            { name: "IMDb", link: "https://www.imdb.com/find/?q={query}", keyword: "imdb" },
            { name: "Steam", link: "https://store.steampowered.com/search/?term={query}", keyword: "steam" },
            { name: "ProtonDB", link: "https://www.protondb.com/search?q={query}", keyword: "proton" },
        ],
    },
    {
        title: "Shops, Mail and People",
        links: [
            { name: "Amazon", link: "https://www.amazon.com/s?k={query}", keyword: "amz" },
            { name: "eBay", link: "https://www.ebay.com/sch/i.html?_nkw={query}", keyword: "ebay" },
            { name: "Flathub", link: "https://flathub.org/apps/search?q={query}", keyword: "flat" },
            { name: "Gmail", link: "https://mail.google.com/mail/u/0/#search/{query}", keyword: "gmail" },
            { name: "Google Drive", link: "https://drive.google.com/drive/search?q={query}", keyword: "drive" },
            { name: "Reddit", link: "https://www.reddit.com/search/?q={query}", keyword: "rd" },
            { name: "X", link: "https://x.com/search?q={query}", keyword: "x" },
        ],
    },
];

module.exports = { LIBRARY };
