import { expect, test } from "bun:test";
import { forecastUrl, places, read, searchUrl, sky } from "../../plugins/weather/forecast.js";
import { chart, closes, percent, price, quote, symbol } from "../../plugins/stocks/quote.js";
import { cashtags, worth } from "../../plugins/stocks/cashtags.js";
import { asked, body, called } from "../../plugins/weather/asks.js";
import { directionsUrl, flightUrl } from "../../plugins/travel/links.js";

test("weather: places and units", () => {
  const [oslo] = places({ results: [{ name: "Oslo", admin1: "Oslo", country: "Norway", latitude: 59.9, longitude: 10.7 }] });
  expect(oslo).toEqual({ name: "Oslo", where: "Norway", latitude: 59.9, longitude: 10.7 });
  expect(places({})).toEqual([]);
  expect(searchUrl("São Paulo")).toContain("S%C3%A3o%20Paulo");
  expect(forecastUrl(oslo, true)).toContain("fahrenheit");
  expect(sky(80, false)).toEqual({ text: "Showers", icon: "cloud-moon-rain" });
});

test("weather: a forecast is read, below zero too", () => {
  const f = read({
    current: { time: "2026-12-24T16:30", temperature_2m: -0.4, apparent_temperature: -5.6, relative_humidity_2m: 80, wind_speed_10m: 11.8, weather_code: 71, is_day: 0 },
    current_units: { wind_speed_10m: "mp/h" },
    hourly: { time: ["2026-12-24T16:00"], temperature_2m: [-3.2], precipitation_probability: [40], weather_code: [0], is_day: [0] },
    daily: { time: ["2026-12-24", "2026-12-25"], weather_code: [3, 0], temperature_2m_max: [1, 2], temperature_2m_min: [-3, -4], precipitation_sum: [0, 1.2], precipitation_probability_max: [40, null], sunrise: ["2026-12-24T09:18", "2026-12-25T09:18"], sunset: ["2026-12-24T15:14", "2026-12-25T15:15"] },
  });
  expect([f.temperature, f.feels, f.wind, f.time]).toEqual(["0°", "-6°", "12 mph", "16:30"]);
  expect(f.hours[0]).toMatchObject({ time: "16:00", temperature: "-3°", rain: 40, icon: "moon" });
  expect(f.days.map((d) => [d.day, d.amount, d.rain])).toEqual([["Today", "", 40], ["Friday", "1.2 mm", 0]]);
  expect(() => read({ error: true, reason: "Too many requests" })).toThrow("Too many requests");
});

test("stocks: symbols and prices", () => {
  expect(["$aapl", "brk.b", "vod:lse", "bank of america"].map(symbol)).toEqual(["AAPL", "BRK.B", "VOD:LSE", undefined]);
  expect([344.55, 1234567.891, 0.0123, -1234.5].map(price)).toEqual(["344.55", "1,234,567.89", "0.0123", "-1,234.50"]);
  expect([0.619, -1.2, 0].map(percent)).toEqual(["+0.62%", "−1.20%", "0.00%"]);
});

test("stocks: answers and their errors", () => {
  const q = quote({ symbol: "AAPL", name: "Apple", exchange: "NASDAQ", currency: "USD", close: "344.55", change: "2.12", percent_change: "0.619", timestamp: 1798122600, last_quote_at: "1798126500", is_market_open: true });
  expect(q).toMatchObject({ price: 344.55, move: 2.12, trading: true, at: 1798126500000, open: undefined });
  expect(() => quote({ code: 429, status: "error", message: "x" })).toThrow("limit");
  expect(closes({ status: "ok", values: [{ close: "3" }, { close: "2" }, { close: "x" }] })).toEqual([2, 3]);
});

test("stocks: the chart's ends touch its edges", () => {
  expect(chart([1, 2, 3])).toBe("▁▅█");
  expect(chart([4, 4])).toBe("▄▄");
  expect(chart([4])).toBe("");
  const year = chart(Array.from({ length: 52 }, (_, i) => i));
  expect([year.length, year[0], year.at(-1)]).toEqual([17, "▁", "█"]);
});

test("travel: links", () => {
  expect(["BA1444", "ay 068", "6E5", "U2 8001", "baw123"].map((f) => flightUrl(f)?.split("/").pop())).toEqual(["BA1444", "AY068", "6E5", "U28001", "BAW123"]);
  expect(["hello", "12", "BA", "BA1444/../x"].map(flightUrl)).toEqual([undefined, undefined, undefined, undefined]);
  expect(directionsUrl("Gare de Lyon & co", "", "transit")).toBe("https://www.google.com/maps/dir/?api=1&destination=Gare%20de%20Lyon%20%26%20co&travelmode=transit");
});

test("weather: a value asked for in root search", () => {
  const of = (text: string) => asked(text)?.pattern;
  expect(["weather in London", "wind in paris in km/h", "high temperature in paris", "humidity in new  york + 5", "weather here", "weather in 4 hours"].map(of)).toEqual(["weather in london", "wind in paris", "high temperature in paris", "humidity in new york", "weather here", "weather in 4 hours"]);
  expect(asked("temperature in são paulo to °F")?.place).toBe("são paulo");
  expect(["weather", "weather in", "weather radar", "windows", "weather in 40 hours", "wind in 3 hours", "tailwind in css"].map(of)).toEqual([undefined, undefined, undefined, undefined, undefined, undefined, undefined]);
  expect(called([{ name: "São Paulo" }], "sao paulo")).toEqual({ name: "São Paulo" });
  expect(called([{ name: "London" }], "lon")).toBeUndefined();
  const f = { temperature: "7°", text: "Overcast", days: [{ low: "3°", high: "9°" }], hours: [{}, { temperature: "6°", text: "Rain", rain: 60 }], values: { high: 9.1, degree: "°C", humidity: 81 } };
  expect(body(asked("high temperature in paris")!, f)).toBe("9.1 °C to °C");
  expect(body(asked("humidity in paris")!, f)).toBe("81% to %");
  expect(body(asked("weather here")!, f)).toBe('"7°, Overcast, 3° to 9°"');
  expect(body(asked("weather in 1 hour")!, f)).toBe('"6°, Rain, 60% rain"');
});

test("stocks: cashtags in a sum", () => {
  expect(cashtags("10 $AAPL + 5 $msft", 4)).toEqual(["AAPL", "MSFT"]);
  expect(cashtags("1000 USD / $MSFT", 4)).toEqual(["MSFT"]);
  expect(["$100 in eur", "$", "$10K", "a$b"].flatMap((q) => cashtags(q, 4))).toEqual([]);
  expect([worth({ price: 344.55, currency: "USD" }), worth({ price: 72.5, currency: "GBp" })]).toEqual(["344.55 usd", "0.725 gbp"]);
});
