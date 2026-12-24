// Shares in a sum: "25 $AAPL", "$MSFT in eur". Each cashtag names its price for the calculator.

/** The symbols of the cashtags in `text`, at most `most`. @param {string} text @param {number} most */
function cashtags(text, most) {
    const found = [...text.matchAll(/(?:^|[\s(*/+-])\$([a-z][a-z0-9]{0,9})(?=$|[\s)*/+-])/gi)].map((m) => m[1].toUpperCase());
    return [...new Set(found)].slice(0, most);
}

/** The price as the calculator reads it. London lists in pence. @param {{ price: number, currency: string }} q */
function worth(q) {
    return /^GB[pX]$/.test(q.currency) ? `${q.price / 100} gbp` : `${q.price} ${q.currency.toLowerCase()}`;
}

module.exports = { cashtags, worth };
