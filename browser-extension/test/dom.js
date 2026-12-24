// As much of a DOM as `page.js` needs: elements, text, and selectors made of tags and attributes.

class Text { constructor(data) { this.nodeType = 3; this.data = data; } get textContent() { return this.data; } }

const PART = /^([a-z0-9-]*)((?:\[[^\]]+\])*)$/i;

function fits(el, selector) {
    return selector.split(",").some((one) => {
        const m = PART.exec(one.trim());
        if (!m) throw new Error(`the test DOM can't read “${one}”`);
        if (m[1] && el.localName !== m[1]) return false;
        return [...m[2].matchAll(/\[([\w-]+)(?:="([^"]*)")?\]/g)].every(([, name, value]) => el.hasAttribute(name) && (value === undefined || el.getAttribute(name) === value));
    });
}

export class Element {
    constructor(tag, attrs = {}, kids = []) {
        this.nodeType = 1;
        this.localName = tag;
        this.attrs = new Map(Object.entries(attrs));
        this.childNodes = [];
        this.parent = null;
        this.style = {};
        this.heard = [];
        this.listeners = {};
        this.isConnected = true;
        this.value = this.localName === "input" || this.localName === "textarea" ? String(attrs.value ?? "") : undefined;
        this.append(...kids);
    }
    append(...kids) { for (const k of kids) { const node = typeof k === "string" ? new Text(k) : k; node.parent = this; this.childNodes.push(node); } }
    remove() { if (this.parent) this.parent.childNodes = this.parent.childNodes.filter((k) => k !== this); this.isConnected = false; }
    get children() { return this.childNodes.filter((k) => k.nodeType === 1); }
    get attributes() { return [...this.attrs].map(([name, value]) => ({ name, value })); }
    getAttribute(name) { return this.attrs.has(name) ? String(this.attrs.get(name)) : null; }
    setAttribute(name, value) { this.attrs.set(name, value); }
    hasAttribute(name) { return this.attrs.has(name); }
    removeAttribute(name) { this.attrs.delete(name); }
    get textContent() { return this.childNodes.map((k) => k.textContent).join(""); }
    set textContent(text) { this.childNodes = text ? [new Text(text)] : []; }
    get hidden() { return this.attrs.has("hidden"); }
    get href() { return new URL(this.getAttribute("href") || "", globalThis.location.href).href; }
    get disabled() { return this.attrs.has("disabled"); }
    get labels() { return globalThis.document.querySelectorAll("label").filter((l) => l.getAttribute("for") && l.getAttribute("for") === this.getAttribute("id")); }
    get options() { return this.querySelectorAll("option").map((o) => { o.value = o.getAttribute("value") ?? o.textContent; return o; }); }
    get selectedOptions() { return this.options.filter((o) => o.value === this.value); }
    get form() { return this.closest("form"); }
    matches(selector) { return fits(this, selector); }
    closest(selector) { for (let e = this; e; e = e.parent) if (e.nodeType === 1 && fits(e, selector)) return e; return null; }
    querySelectorAll(selector) { return this.children.flatMap((k) => [...(fits(k, selector) ? [k] : []), ...k.querySelectorAll(selector)]); }
    querySelector(selector) { return this.querySelectorAll(selector)[0] || null; }
    cloneNode() { const twin = new Element(this.localName, Object.fromEntries(this.attrs)); for (const k of this.childNodes) twin.append(k.nodeType === 3 ? k.data : k.cloneNode()); return twin; }
    get outerHTML() { return `<${this.localName}${this.attributes.map((a) => ` ${a.name}="${a.value}"`).join("")}>${this.childNodes.map((k) => (k.nodeType === 3 ? k.data : k.outerHTML)).join("")}</${this.localName}>`; }
    attachShadow() { return new Element("shadow"); }
    addEventListener(name, does) { this.listeners[name] = does; }
    dispatchEvent(event) { this.heard.push(event.type); return true; }
    focus() {}
    click() { this.heard.push("click"); }
    requestSubmit() { this.heard.push("submit"); }
}

/** @returns {Element} */
export const h = (tag, attrs, ...kids) => new Element(tag, attrs || {}, kids);

/** Makes `kids` the page at `url`. */
export function page(url, ...kids) {
    const body = h("body", {}, ...kids);
    const root = h("html", {}, h("head"), body);
    globalThis.location = new URL(url);
    globalThis.document = {
        body,
        documentElement: root,
        querySelectorAll: (s) => root.querySelectorAll(s),
        querySelector: (s) => root.querySelector(s),
        getElementById: (id) => root.querySelector(`[id="${id}"]`),
        createElement: (tag) => new Element(tag),
    };
    class Happening { constructor(type) { this.type = type; } }
    Object.assign(globalThis, { Event: Happening, InputEvent: Happening, KeyboardEvent: Happening, MouseEvent: Happening, PointerEvent: Happening, MutationObserver: class { observe() {} disconnect() {} } });
    return body;
}
