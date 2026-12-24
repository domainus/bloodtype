// Words for time zones that aren't IANA cities. Every IANA city (`tokyo`, `new_york`, `UTC`) is
// already a core name, so these are only what people type that isn't one.

// Short names. A zone abbreviation names the place's zone, not a fixed offset: `pst` in July is
// Pacific Daylight Time, which is what someone typing it means. Ambiguous abbreviations pick the most
// common reading: `cst` is US Central, `ist` is India. Not here, because other units own them or
// they read as words: `pt` (pint), `et`, `ct`, `at`.
/** @type {Array<[string, string, string[]]>} */
const ZONES = [
    // United States and Canada
    ["nyc", "America/New_York", ["ny", "boston", "washington", "miami", "atlanta", "philadelphia", "orlando"]],
    ["est", "America/New_York", ["edt", "eastern"]],
    ["cst", "America/Chicago", ["cdt", "central", "dallas", "houston", "austin"]],
    ["mst", "America/Denver", ["mdt", "mountain"]],
    ["pst", "America/Los_Angeles", ["pdt", "pacific", "sf", "la", "seattle", "portland"]],
    ["akst", "America/Anchorage", ["akdt"]],
    ["hst", "Pacific/Honolulu", ["hawaii", "maui", "waikiki"]],
    ["montreal", "America/Toronto", ["ottawa", "montréal"]],
    // Europe
    ["ldn", "Europe/London", ["uk", "bst", "manchester", "edinburgh", "stonehenge"]],
    ["gmt", "Etc/GMT", []],
    ["cet", "Europe/Paris", ["cest"]],
    ["eet", "Europe/Athens", ["eest"]],
    ["wet", "Europe/Lisbon", ["west"]],
    ["munich", "Europe/Berlin", ["frankfurt", "hamburg", "cologne", "münchen", "köln"]],
    ["barcelona", "Europe/Madrid", ["ibiza", "mallorca"]],
    ["milan", "Europe/Rome", ["venice", "florence", "naples", "pompeii"]],
    ["geneva", "Europe/Zurich", ["zürich", "zermatt"]],
    ["santorini", "Europe/Athens", ["mykonos"]],
    ["tenerife", "Atlantic/Canary", []],
    ["versailles", "Europe/Paris", []],
    // Asia and Oceania
    ["ist", "Asia/Kolkata", ["india", "mumbai", "delhi", "bangalore", "bengaluru", "goa"]],
    ["jst", "Asia/Tokyo", ["japan", "osaka", "kyoto"]],
    ["kst", "Asia/Seoul", ["korea"]],
    ["beijing", "Asia/Shanghai", ["china", "shenzhen"]],
    ["hkt", "Asia/Hong_Kong", ["hk"]],
    ["sgt", "Asia/Singapore", []],
    ["bali", "Asia/Makassar", []],
    ["phuket", "Asia/Bangkok", []],
    ["petra", "Asia/Amman", []],
    ["aest", "Australia/Sydney", ["aedt", "canberra"]],
    ["awst", "Australia/Perth", []],
    ["uluru", "Australia/Darwin", []],
    ["nzst", "Pacific/Auckland", ["nzdt", "wellington", "nz", "queenstown"]],
    // Elsewhere
    ["giza", "Africa/Cairo", []],
    ["zanzibar", "Africa/Dar_es_Salaam", []],
    ["bogotá", "America/Bogota", []],
    ["cancún", "America/Cancun", []],
];

// Places of several words, which the calculator reads as one name wherever a zone fits.
/** @type {Array<[string, string]>} */
const TWO_WORD_PLACES = [
    ["new york", "America/New_York"],
    ["los angeles", "America/Los_Angeles"],
    ["san francisco", "America/Los_Angeles"],
    ["san diego", "America/Los_Angeles"],
    ["las vegas", "America/Los_Angeles"],
    ["salt lake city", "America/Denver"],
    ["mexico city", "America/Mexico_City"],
    ["sao paulo", "America/Sao_Paulo"],
    ["são paulo", "America/Sao_Paulo"],
    ["rio de janeiro", "America/Sao_Paulo"],
    ["buenos aires", "America/Argentina/Buenos_Aires"],
    ["hong kong", "Asia/Hong_Kong"],
    ["kuala lumpur", "Asia/Kuala_Lumpur"],
    ["new delhi", "Asia/Kolkata"],
    ["tel aviv", "Asia/Jerusalem"],
    ["abu dhabi", "Asia/Dubai"],
    ["cape town", "Africa/Johannesburg"],
    ["grand canyon", "America/Phoenix"],
    ["niagara falls", "America/Toronto"],
    ["machu picchu", "America/Lima"],
    ["taj mahal", "Asia/Kolkata"],
    ["mount fuji", "Asia/Tokyo"],
    ["angkor wat", "Asia/Phnom_Penh"],
    ["eiffel tower", "Europe/Paris"],
    ["big ben", "Europe/London"],
];

// The busiest airports by IATA code, by zone.
/** @type {Record<string, string>} */
const AIRPORTS = {
    "America/New_York": "JFK LGA EWR BOS IAD DCA BWI PHL ATL MIA FLL MCO TPA CLT DTW PIT CLE RDU",
    "America/Chicago": "ORD MDW DFW IAH AUS MSP STL MCI MSY BNA",
    "America/Denver": "SLC",
    "America/Phoenix": "PHX",
    "America/Los_Angeles": "LAX SFO SJC OAK SMF PDX",
    "America/Anchorage": "ANC",
    "Pacific/Honolulu": "HNL OGG",
    "America/Toronto": "YYZ YUL YOW",
    "America/Vancouver": "YVR",
    "America/Edmonton": "YYC YEG",
    "America/Mexico_City": "MEX GDL",
    "America/Cancun": "CUN",
    "America/Panama": "PTY",
    "America/Bogota": "BOG",
    "America/Lima": "LIM",
    "America/Santiago": "SCL",
    "America/Sao_Paulo": "GRU GIG",
    "America/Argentina/Buenos_Aires": "EZE",
    "Europe/London": "LHR LGW STN LTN EDI",
    "Europe/Dublin": "DUB",
    "Europe/Paris": "CDG ORY NCE LYS",
    "Europe/Amsterdam": "AMS",
    "Europe/Brussels": "BRU",
    "Europe/Berlin": "BER FRA MUC HAM DUS",
    "Europe/Zurich": "ZRH GVA",
    "Europe/Vienna": "VIE",
    "Europe/Prague": "PRG",
    "Europe/Warsaw": "WAW",
    "Europe/Budapest": "BUD",
    "Europe/Copenhagen": "CPH",
    "Europe/Stockholm": "ARN",
    "Europe/Oslo": "OSL",
    "Europe/Helsinki": "HEL",
    "Atlantic/Reykjavik": "KEF",
    "Europe/Madrid": "BCN AGP PMI",
    "Europe/Lisbon": "LIS OPO",
    "Europe/Rome": "FCO MXP VCE",
    "Europe/Athens": "ATH",
    "Europe/Istanbul": "SAW",
    "Asia/Dubai": "DXB AUH",
    "Asia/Qatar": "DOH",
    "Asia/Jerusalem": "TLV",
    "Africa/Cairo": "CAI",
    "Africa/Johannesburg": "JNB CPT",
    "Africa/Nairobi": "NBO",
    "Asia/Kolkata": "BOM BLR MAA HYD",
    "Asia/Singapore": "SIN",
    "Asia/Kuala_Lumpur": "KUL",
    "Asia/Bangkok": "BKK HKT DMK",
    "Asia/Jakarta": "CGK",
    "Asia/Makassar": "DPS",
    "Asia/Manila": "MNL",
    "Asia/Ho_Chi_Minh": "SGN HAN",
    "Asia/Hong_Kong": "HKG",
    "Asia/Taipei": "TPE",
    "Asia/Shanghai": "PVG SHA PEK PKX",
    "Asia/Seoul": "ICN GMP",
    "Asia/Tokyo": "HND NRT KIX",
    "Australia/Sydney": "SYD",
    "Australia/Melbourne": "MEL",
    "Australia/Brisbane": "BNE",
    "Pacific/Auckland": "AKL CHC",
};

// Codes that are also words, units, currencies or zones here: only after `time in`.
/** @type {Record<string, string>} */
const WORDY_AIRPORTS = {
    sea: "America/Los_Angeles",
    las: "America/Los_Angeles",
    den: "America/Denver",
    man: "Europe/London",
    mad: "Europe/Madrid",
    del: "Asia/Kolkata",
    per: "Australia/Perth",
};

/** Each airport's code and zone. @type {Array<[string, string]>} */
const CODES = Object.keys(AIRPORTS).flatMap((id) => AIRPORTS[id].split(" ").map((code) => /** @type {[string, string]} */ ([code, id])));

module.exports = { ZONES, TWO_WORD_PLACES, CODES, WORDY_AIRPORTS };
