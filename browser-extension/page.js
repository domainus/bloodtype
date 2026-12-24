// What Blood Type does inside a page. The background script puts this file in a tab, in a world of its own that the
// page's scripts can't reach, and calls `run`. Only for a tab the user said yes to, or read themself.
//
// Two rules are kept here, on the live page, whatever Blood Type or a model asked for: password, one-time
// code and payment fields are never read or filled, and what sends, buys, posts or deletes is done only
// when the order carries the user's yes to that very button.
(() => {
    if (globalThis.bloodtypePage) return;

    const MOST_TEXT = 200_000;
    const MOST_ELEMENTS = 500;
    const SKIPPED = new Set(["script", "style", "noscript", "template", "svg", "canvas", "iframe", "object", "embed", "head", "select", "input", "textarea", "button"]);
    /** Around the text of a page read whole. */
    const FRAME = new Set(["nav", "footer", "aside"]);
    const ACTS = 'a[href],button,input,select,textarea,summary,[contenteditable=""],[contenteditable="true"],[role="button"],[role="link"],[role="checkbox"],[role="radio"],[role="tab"],[role="menuitem"],[role="option"],[role="switch"],[role="combobox"],[role="textbox"],[role="searchbox"]';

    const SECRET_NAME = /\b(?:user)?pass(?!enger|port|age|ing|ive)|pwd|passcode|\botp\b|one.?time|2fa|mfa|totp|verif\w*.?code|security.?code|auth\w*.?code|sms.?code|\bcode\b.*(sent|e-?mail|phone)|\bcvv|\bcvc|\bcsc\b|card.?(number|num|no\b|holder)|\bcc.?(num|exp|name|csc|cvc)|credit.?card|debit.?card|expir|\biban\b|\bbic\b|routing|account.?(number|no\b)|sort.?code|\bssn\b|social.?security|\bpin\b|secret|api.?key|private.?key|recovery|seed.?phrase|passwort|kennwort|kartennummer|sicherheitscode|mot.de.passe|num[eé]ro.de.(carte|compte)|contrase|n[uú]mero.de.(tarjeta|cuenta)|senha|cart[aã]o|wachtwoord|kaartnummer|has[lł]o|парол|номер карты|код из|密码|密碼|验证码|驗證碼|卡号|パスワード|暗証|認証コード|カード番号|비밀번호|인증번호|카드.?번호/i;

    // The same words as `RISKY` in libs/browser/speech.blood, which judges for itself.
    const RISKY = /\b(send|submit|post|publish|reply|respond|comment|tweet|share|invite|buy|purchase|order|pay|checkout|check out|subscribe|unsubscribe|donate|transfer|withdraw|deposit|book|reserve|confirm|delete|remove|erase|discard|destroy|empty|clear|deactivate|close account|cancel|sign|accept|agree|approve|authori[sz]e|allow|grant|merge|deploy|release|apply|bid|senden|absenden|teilen|kaufen|bestellen|bezahlen|zahlen|buchen|entfernen|kündigen|bestätigen|envoyer|publier|acheter|commander|payer|supprimer|partager|confirmer|enviar|publicar|comprar|pagar|eliminar|borrar|reservar|confirmar|invia|pubblica|acquista|compra|paga|elimina|conferma|excluir|apagar|verzenden|versturen|plaatsen|kopen|betalen|verwijderen|bevestigen)\b|löschen|veröffentlichen|répondre|réserver|отправ|опублик|купить|оплат|удал|подтверд|送信|投稿|購入|注文|支払|削除|公開|予約|確認|发送|發送|提交|购买|購買|支付|付款|删除|刪除|发布|發佈|确认|보내기|전송|구매|결제|삭제|게시|확인/i;
    const SEARCH = /search|query|filter|find|\bq\b|such|recherche|buscar|cerca|zoek|поиск|検索|搜索|검색/i;

    /** Elements an outline named. A reference stands for the same element as long as it is in the page. */
    const refs = new Map();
    const names = new WeakMap();
    let last = 0;

    /** Inputs that were a password once: "show password" turns them into text. */
    const once = new WeakSet();

    const attr = (el, name) => (el.getAttribute && el.getAttribute(name)) || "";
    const squash = (text) => String(text || "").replace(/\s+/g, " ").trim();
    const short = (text, most = 100) => { const s = squash(text); return s.length > most ? `${s.slice(0, most - 1)}…` : s; };

    /** A node's children as they are drawn: through open shadow roots and slots. */
    function kids(node) {
        if (node.localName === "slot" && node.assignedNodes) { const given = node.assignedNodes(); if (given.length) return given; }
        return [...((node.shadowRoot || node).childNodes || [])];
    }

    function visible(el) {
        if (el === bar.host || el.hidden) return false;
        if (el.checkVisibility) return el.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true });
        return true;
    }

    /** Every element under `root` that shows, in order. */
    function* elements(root) {
        for (const kid of kids(root)) {
            if (kid.nodeType !== 1 || !visible(kid)) continue;
            yield kid;
            yield* elements(kid);
        }
    }

    function labelsOf(el) {
        const by = attr(el, "aria-labelledby").split(/\s+/).filter(Boolean).map((id) => { const l = document.getElementById(id); return l ? l.textContent : ""; });
        const labels = el.labels ? [...el.labels].map((l) => l.textContent) : [];
        return [...by, ...labels].map(squash).filter(Boolean).join(" ");
    }

    /** What a person would call the element. */
    function nameOf(el) {
        const tag = el.localName;
        const pressed = tag === "input" && /^(submit|button|reset|image)$/.test(attr(el, "type"));
        const field = tag === "textarea" || tag === "select" || (tag === "input" && !pressed);
        const picture = !field && el.querySelector ? el.querySelector("img[alt],svg[aria-label],[title]") : null;
        const own = field ? "" : pressed ? attr(el, "value") || attr(el, "alt") : el.textContent;
        for (const said of [attr(el, "aria-label"), labelsOf(el), own, attr(el, "placeholder"), attr(el, "title"), picture && (attr(picture, "alt") || attr(picture, "aria-label") || attr(picture, "title")), field ? attr(el, "name") : ""]) {
            const s = short(said);
            if (s) return s;
        }
        return "";
    }

    /** A field nobody but the user reads or fills. */
    function secret(el) {
        const tag = el.localName;
        if (tag !== "input" && tag !== "textarea" && tag !== "select") return false;
        const type = attr(el, "type").toLowerCase();
        if (type === "password") once.add(el);
        if (once.has(el) || type === "hidden") return true;
        if (/^(submit|button|reset|image|checkbox|radio|range|color)$/.test(type)) return false;
        if (/one-time-code|password|(^|\s)cc-|transaction-/.test(attr(el, "autocomplete").toLowerCase())) return true;
        // Boxes of one character each are a code's.
        if (tag === "input" && attr(el, "maxlength") === "1") return true;
        const said = [attr(el, "name"), attr(el, "id"), attr(el, "placeholder"), attr(el, "aria-label"), attr(el, "data-testid"), labelsOf(el)].join(" ").replace(/([a-z])([A-Z])/g, "$1 $2").replace(/[_-]+/g, " ");
        return SECRET_NAME.test(said);
    }

    function roleOf(el) {
        const said = attr(el, "role").split(" ")[0];
        if (said) return said;
        const type = attr(el, "type").toLowerCase();
        switch (el.localName) {
            case "a": return "link";
            case "button": case "summary": return "button";
            case "select": return "select";
            case "textarea": return "textbox";
            case "input": return /^(submit|button|reset|image)$/.test(type) ? "button" : /^(checkbox|radio)$/.test(type) ? type : type === "search" ? "searchbox" : type === "file" ? "file" : "textbox";
            default: return "textbox";
        }
    }

    const editable = (el) => attr(el, "contenteditable") === "true" || (el.hasAttribute && el.hasAttribute("contenteditable") && attr(el, "contenteditable") === "");

    function refOf(el) {
        let ref = names.get(el);
        if (!ref) { ref = `e${++last}`; names.set(el, ref); }
        refs.set(ref, el);
        return ref;
    }

    function pick(ref) {
        const el = refs.get(ref);
        if (!el || !el.isConnected) throw new Error(`${ref} isn't on the page any more. Take a new outline`);
        return el;
    }

    /** The headings, and everything that can be used, each with a reference. */
    function outline() {
        const lines = [];
        let n = 0, left = 0;
        for (const el of elements(document.body)) {
            if (/^h[1-4]$/.test(el.localName)) { const text = short(el.textContent, 120); if (text) lines.push(`${"#".repeat(Number(el.localName[1]))} ${text}`); continue; }
            if (!el.matches || !el.matches(ACTS)) continue;
            if (++n > MOST_ELEMENTS) { left++; continue; }
            const role = roleOf(el);
            let line = `[${refOf(el)}] ${role} "${nameOf(el)}"`;
            if (secret(el)) line += " (private: only the user can fill it)";
            else if (role === "link") line += ` → ${shorter(el.href)}`;
            else if (role === "checkbox" || role === "radio" || role === "switch") line += el.checked || attr(el, "aria-checked") === "true" ? " (on)" : " (off)";
            else if (el.localName === "select") line += ` = "${short(el.selectedOptions && el.selectedOptions[0] ? el.selectedOptions[0].textContent : "")}" of ${JSON.stringify([...el.options].slice(0, 30).map((o) => short(o.textContent, 40)))}`;
            else if (role === "textbox" || role === "searchbox" || role === "combobox") { const value = el.value === undefined ? el.textContent : el.value; if (value) line += ` = "${short(value)}"`; }
            if (el.disabled || attr(el, "aria-disabled") === "true") line += " (disabled)";
            lines.push(line);
        }
        if (left) lines.push(`… and ${left} more. Scroll or read a part with a selector`);
        return lines.join("\n");
    }

    /** An address as it reads on its own site. */
    function shorter(href) {
        try { const u = new URL(href, location.href); return short(u.origin === location.origin ? u.pathname + u.search : u.href, 120); } catch { return short(href, 120); }
    }

    function link(el, attribute) {
        try { const u = new URL(attr(el, attribute), location.href); return /^(https?|mailto):$/.test(u.protocol) ? u.href : ""; } catch { return ""; }
    }

    function markdown(root, whole) {
        /** Text on a line. */
        const inline = (node) => {
            if (node.nodeType === 3) return node.data.replace(/\s+/g, " ");
            if (node.nodeType !== 1 || !visible(node)) return "";
            const tag = node.localName;
            if (tag === "br") return "\n";
            if (tag === "img") { const alt = squash(attr(node, "alt")); return alt ? `![${alt}](${link(node, "src")})` : ""; }
            if (SKIPPED.has(tag)) return "";
            const text = kids(node).map(inline).join("");
            const bare = text.trim();
            if (!bare) return text;
            if (tag === "a") { const to = link(node, "href"); return to ? `[${bare.replace(/\n+/g, " ")}](${to})` : text; }
            if (tag === "strong" || tag === "b") return `**${bare}**`;
            if (tag === "em" || tag === "i") return `*${bare}*`;
            if (tag === "code") return `\`${bare}\``;
            return text;
        };
        const BLOCK = /^(address|article|aside|blockquote|body|dd|details|div|dl|dt|fieldset|figcaption|figure|footer|form|h[1-6]|header|hr|li|main|nav|ol|p|pre|section|summary|table|tbody|td|tfoot|th|thead|tr|ul)$/;
        const holdsBlocks = (node) => kids(node).some((k) => k.nodeType === 1 && (BLOCK.test(k.localName) || k.shadowRoot || holdsBlocks(k)));
        const out = [];
        const push = (text) => { const t = text.replace(/[ \t]*\n[ \t]*/g, "\n").trim(); if (t) out.push(t); };
        const part = (node) => { const m = out.length; blocks(node); return out.splice(m).join("\n\n"); };
        const list = (node, depth) => {
            let n = Number(attr(node, "start")) || 1;
            const lines = [];
            for (const li of kids(node)) {
                if (li.nodeType !== 1 || !visible(li)) continue;
                const mark = node.localName === "ol" ? `${n++}. ` : "- ";
                const text = (holdsBlocks(li) ? part(li) : inline(li).trim()).split("\n").filter((l, i, all) => l || all[i - 1]).join(`\n${"  "}`);
                if (text) lines.push(mark + text);
            }
            return lines.join("\n");
        };
        const table = (node) => {
            const rows = [...node.querySelectorAll("tr")].filter(visible).map((tr) => kids(tr).filter((c) => c.nodeType === 1 && /^t[dh]$/.test(c.localName)).map((c) => squash(inline(c)).replace(/\|/g, "\\|")));
            const wide = Math.max(0, ...rows.map((r) => r.length));
            if (!wide) return "";
            // A table with one cell a row only lays things out.
            if (wide === 1) return rows.map((r) => r[0]).filter(Boolean).join("\n\n");
            const line = (r) => `| ${Array.from({ length: wide }, (_, i) => r[i] || "").join(" | ")} |`;
            return [line(rows[0]), `|${" --- |".repeat(wide)}`, ...rows.slice(1).map(line)].join("\n");
        };
        const blocks = (node) => {
            let run = "";
            const flush = () => { push(run); run = ""; };
            for (const kid of kids(node)) {
                if (kid.nodeType !== 1) { if (kid.nodeType === 3) run += inline(kid); continue; }
                const tag = kid.localName;
                if (!visible(kid) || SKIPPED.has(tag) || (whole && FRAME.has(tag))) continue;
                if (!BLOCK.test(tag) && !holdsBlocks(kid) && !kid.shadowRoot) { run += inline(kid); continue; }
                flush();
                if (/^h[1-6]$/.test(tag)) { const t = squash(inline(kid)); if (t) out.push(`${"#".repeat(Number(tag[1]))} ${t}`); }
                else if (tag === "pre") out.push(`\`\`\`\n${kid.textContent.replace(/\n$/, "")}\n\`\`\``);
                else if (tag === "blockquote") { const t = part(kid); if (t) out.push(t.split("\n").map((l) => `> ${l}`.trimEnd()).join("\n")); }
                else if (tag === "ul" || tag === "ol") { const t = list(kid); if (t) out.push(t); }
                else if (tag === "table") { const t = table(kid); if (t) out.push(t); }
                else if (tag === "hr") out.push("---");
                else blocks(kid);
            }
            flush();
        };
        blocks(root);
        return out.join("\n\n");
    }

    /** The markup, without what runs, hides or is private. */
    function html(el) {
        const copy = el.cloneNode(true);
        const all = [[el, copy]];
        // The copy's nodes pair with the live ones, which know what they are.
        for (const [live, twin] of all) [...live.children].forEach((k, i) => all.push([k, twin.children[i]]));
        for (const [live, twin] of all.slice(1).reverse()) {
            if (/^(script|style|noscript|template|iframe)$/.test(live.localName) || live === bar.host || (live.localName === "input" && attr(live, "type").toLowerCase() === "hidden")) { twin.remove(); continue; }
            if (secret(live)) { twin.removeAttribute("value"); twin.textContent = ""; }
            for (const a of [...twin.attributes]) if (/^on/i.test(a.name) || a.name === "nonce" || a.name === "srcdoc") twin.removeAttribute(a.name);
        }
        if (secret(el)) copy.removeAttribute("value");
        // A token in a page's head is as good as a password.
        for (const meta of copy.querySelectorAll ? copy.querySelectorAll("meta") : []) if (/csrf|xsrf|token/i.test(attr(meta, "name"))) meta.remove();
        return copy.outerHTML;
    }

    function plain(root) {
        return markdown(root, false).replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1").replace(/^#+ |\*\*|`/gm, "");
    }

    function read({ selector, format, offset }) {
        let found;
        try { found = selector ? [...document.querySelectorAll(selector)] : [format === "html" ? document.documentElement : document.body]; } catch { throw new Error(`“${selector}” isn't a CSS selector`); }
        found = found.filter((el) => el && !secret(el) && el !== bar.host);
        const text = found.map((el) => (format === "html" ? html(el) : format === "text" ? plain(el) : markdown(el, !selector))).filter(Boolean).join("\n\n");
        const from = Math.max(0, Number(offset) || 0);
        const part = text.slice(from, from + MOST_TEXT);
        return { text: part, length: text.length, ...(from + part.length < text.length ? { next: from + part.length } : {}) };
    }

    const formOf = (el) => el.form || (el.closest ? el.closest("form") : null);

    /** A search is the only form that is sent without asking. A form without a method may still post, by script. */
    function searches(form) {
        if (attr(form, "method").toLowerCase() === "post") return false;
        const fields = [...form.querySelectorAll("input,textarea,select")].filter((f) => !/^(hidden|submit|button|image|reset)$/.test(attr(f, "type").toLowerCase()));
        if (fields.some((f) => f.localName === "textarea" || secret(f))) return false;
        return attr(form, "role") === "search" || fields.some((f) => attr(f, "type").toLowerCase() === "search" || SEARCH.test(`${attr(f, "name")} ${attr(f, "aria-label")} ${attr(f, "placeholder")}`));
    }

    /** What can't be taken back about a click on `el`, or null. */
    function clickRisk(at) {
        // The page hears the click on whatever holds the element.
        const el = (at.closest && at.closest('a[href],button,summary,[role="button"],[role="menuitem"],[role="link"],input,label')) || at;
        const name = nameOf(el);
        const role = roleOf(el);
        if (role === "link" && el.localName === "a") return RISKY.test(name) && name.split(" ").length <= 3 ? name : null;
        if (RISKY.test(name)) return name;
        if (el.localName === "label" || /^(checkbox|radio|switch|tab|option|select|combobox|searchbox)$/.test(role) || (role === "textbox" && (el.localName !== "div" || editable(el)))) return null;
        const form = formOf(el);
        const type = attr(el, "type").toLowerCase();
        const sends = form && ((el.localName === "button" && (!type || type === "submit")) || (el.localName === "input" && /^(submit|image)$/.test(type)));
        if (sends && (attr(el, "formmethod").toLowerCase() === "post" || !searches(form))) return name || "Send the form";
        return name ? null : "A button without a name";
    }

    /** The same about pressing Enter in `el`. */
    function enterRisk(el) {
        const name = nameOf(el);
        const form = formOf(el);
        if (el.localName === "input" && (form ? searches(form) : roleOf(el) === "searchbox" || SEARCH.test(`${attr(el, "name")} ${name}`))) return null;
        return `Enter in “${name || "a field"}”`;
    }

    function risk(act) {
        if (act.action === "click") return clickRisk(pick(act.ref));
        if (act.action === "type" && act.enter) return enterRisk(pick(act.ref));
        return null;
    }

    function press(el) {
        el.scrollIntoView && el.scrollIntoView({ block: "center" });
        const box = el.getBoundingClientRect ? el.getBoundingClientRect() : { left: 0, top: 0, width: 0, height: 0 };
        const how = { bubbles: true, cancelable: true, composed: true, clientX: box.left + box.width / 2, clientY: box.top + box.height / 2 };
        el.dispatchEvent(new PointerEvent("pointerdown", how));
        el.dispatchEvent(new MouseEvent("mousedown", how));
        el.focus && el.focus();
        el.dispatchEvent(new PointerEvent("pointerup", how));
        el.dispatchEvent(new MouseEvent("mouseup", how));
        el.click();
    }

    function type(el, text, enter) {
        if (attr(el, "type").toLowerCase() === "file") throw new Error("Only the user can choose files");
        if (editable(el)) {
            el.focus();
            getSelection().selectAllChildren(el);
            document.execCommand("insertText", false, text);
        } else if (el.localName === "input" || el.localName === "textarea") {
            el.focus();
            // Through the element's own setter, or a page made with React doesn't notice.
            Object.getOwnPropertyDescriptor(Object.getPrototypeOf(el), "value").set.call(el, text);
            el.dispatchEvent(new InputEvent("input", { bubbles: true, data: text, inputType: "insertText" }));
            el.dispatchEvent(new Event("change", { bubbles: true }));
        } else throw new Error("That isn't a field to type in");
        if (!enter) return;
        const key = { key: "Enter", code: "Enter", keyCode: 13, which: 13, bubbles: true, cancelable: true, composed: true };
        const went = el.dispatchEvent(new KeyboardEvent("keydown", key));
        el.dispatchEvent(new KeyboardEvent("keyup", key));
        const form = formOf(el);
        if (went && form && el.localName === "input") form.requestSubmit();
    }

    function choose(el, value) {
        if (el.localName !== "select") throw new Error("That isn't a list to choose from");
        const want = squash(value).toLowerCase();
        const option = [...el.options].find((o) => o.value === value || squash(o.textContent).toLowerCase() === want);
        if (!option) throw new Error(`There is no “${value}”. The choices are: ${[...el.options].map((o) => squash(o.textContent)).join(", ")}`);
        el.value = option.value;
        el.dispatchEvent(new Event("input", { bubbles: true }));
        el.dispatchEvent(new Event("change", { bubbles: true }));
    }

    function scroll({ ref, to }) {
        if (ref) return pick(ref).scrollIntoView({ block: "center" });
        const page = innerHeight * 0.85;
        scrollBy({ top: to === "top" ? -1e9 : to === "bottom" ? 1e9 : to === "up" ? -page : page });
    }

    async function wait({ text, selector, seconds }) {
        const until = Date.now() + Math.min(Math.max(Number(seconds) || 5, 0), 10) * 1000;
        for (;;) {
            if (selector ? document.querySelector(selector) : text ? squash(document.body.textContent).includes(squash(text)) : false) return;
            if (Date.now() >= until) { if (selector || text) throw new Error("It didn't show up in time"); return; }
            await new Promise((done) => setTimeout(done, 200));
        }
    }

    async function act(order) {
        const el = order.ref ? pick(order.ref) : null;
        if (el && /^(click|type|select)$/.test(order.action)) {
            if (secret(el)) throw new Error("That field is private (a password, a code or a payment). Only the user can fill it: ask them to");
            if (el.disabled) throw new Error(`${order.ref} is disabled`);
        }
        const grave = risk(order);
        if (grave && order.sure !== grave) return { risk: grave };
        switch (order.action) {
            case "click": press(el); break;
            case "type": type(el, String(order.text ?? ""), order.enter === true); break;
            case "select": choose(el, String(order.value ?? "")); break;
            case "scroll": scroll(order); break;
            case "wait": await wait(order); break;
            default: throw new Error(`There is no action “${order.action}”`);
        }
        return { value: "done" };
    }

    /** The strip that says the tab is in use. In a closed shadow root, so the page can't dress it up. */
    const bar = {
        host: null,
        lost: 0,
        show() {
            if (bar.host && bar.host.isConnected) return;
            const host = document.createElement("blood-type-bar");
            host.style.cssText = "all:initial!important;position:fixed!important;top:8px!important;left:50%!important;transform:translateX(-50%)!important;z-index:2147483647!important";
            const root = host.attachShadow({ mode: "closed" });
            const box = document.createElement("div");
            box.style.cssText = "display:flex;gap:12px;align-items:center;padding:6px 6px 6px 14px;border-radius:999px;background:#1c1c1e;color:#fff;font:500 13px system-ui,sans-serif;box-shadow:0 4px 20px rgba(0,0,0,.35)";
            box.setAttribute("role", "status");
            const stop = document.createElement("button");
            stop.style.cssText = "all:unset;cursor:pointer;padding:4px 12px;border-radius:999px;background:#fff;color:#1c1c1e;font:600 13px system-ui,sans-serif";
            stop.textContent = "Stop";
            stop.addEventListener("click", () => { (globalThis.browser ?? globalThis.chrome).runtime.sendMessage({ stop: true }); bar.hide(); });
            box.append("Blood Type is using this tab", stop);
            root.append(box);
            bar.host = host;
            document.documentElement.append(host);
            // A page that takes it away gets it back, up to a point: Blood Type stops when it can't show it.
            bar.watch = new MutationObserver(() => {
                if (!bar.host || bar.host.isConnected) return;
                if (++bar.lost > 5) { (globalThis.browser ?? globalThis.chrome).runtime.sendMessage({ stop: true }); bar.hide(); return; }
                document.documentElement.append(bar.host);
            });
            bar.watch.observe(document.documentElement, { childList: true });
        },
        hide() {
            if (bar.watch) bar.watch.disconnect();
            if (bar.host) bar.host.remove();
            bar.host = null;
            bar.lost = 0;
        },
    };

    /** Does one order. A page that is on another site by now gets nothing. */
    async function run(order) {
        if (location.host !== order.site) return { moved: true };
        try {
            if (order.bar) bar.show();
            switch (order.do) {
                case "judge": { const el = order.ref ? pick(order.ref) : null; return { label: el ? nameOf(el) : "", kind: el ? roleOf(el) : "", risk: el && secret(el) ? null : risk(order) }; }
                case "read": return { value: read(order) };
                case "outline": return { value: { text: outline() } };
                case "act": return await act(order);
                case "bar": return { value: "shown" };
                case "release": bar.hide(); return { value: "hidden" };
                default: throw new Error("Blood Type asked for something this extension doesn't know. Reload the extension");
            }
        } catch (e) {
            return { error: String((e && e.message) || e) };
        }
    }

    globalThis.bloodtypePage = { run };
    if (typeof module !== "undefined") module.exports = { run, secret, nameOf, clickRisk, enterRisk, outline, markdown, read, bar, refOf };
})();
