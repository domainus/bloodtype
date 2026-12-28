import { expect, test } from "bun:test";
import { CODES, NAMES, prompt, read, split } from "../../plugins/translate/languages.js";
import * as libre from "../../plugins/translate/libre.js";

test("a sentence that ends like a language stays whole", () => {
  expect(split("sail the ship to port")).toEqual({ text: "sail the ship to port" });
  expect(split("give food to cat")).toEqual({ text: "give food to cat" });
  expect(split("hello in Chinese").to).toBe("Chinese (Simplified)");
});

test("typed text may end with its language", () => {
  expect(split("hello in german")).toEqual({ text: "hello", to: "German" });
  expect(split('"good night" into french')).toEqual({ text: "good night", to: "French" });
  expect(split("I live in the woods")).toEqual({ text: "I live in the woods" });
});

test("the model's answer is taken apart, and one out of form is kept whole", () => {
  expect(read("From: English\nTo: German\n\nHallo\n\nWelt", undefined, "German")).toEqual({ from: "English", to: "German", text: "Hallo\n\nWelt" });
  expect(read("Hallo", undefined, "German")).toEqual({ from: "", to: "German", text: "Hallo" });
});

test("only an open source may be turned back", () => {
  expect(prompt("x", undefined, "German", "English", "n")).toContain("into English instead");
  expect(prompt("x", "French", "German", "English", "n")).not.toContain("instead");
});

test("the LibreTranslate request keeps text and key off the command line", () => {
  const { args, stdin } = libre.request("http://localhost:5000/translate", "k3y", 'say "hi"\n\\ ok', undefined, "German");
  expect(args.join(" ")).not.toContain("k3y");
  expect(args[0]).toBe("-q");
  expect(stdin.trim().split("\n").length).toBe(3);
  expect(stdin).toContain('source\\":\\"auto');
});

test("server addresses", () => {
  expect(libre.endpoint("http://localhost:5000/")).toBe("http://localhost:5000/translate");
  expect(libre.endpoint("localhost")).toBe(undefined);
});

test("server answers", () => {
  expect(libre.read('{"translatedText":"Hallo","detectedLanguage":{"language":"en"}}', undefined, "German")).toEqual({ from: "English", to: "German", text: "Hallo" });
  expect(() => libre.read('{"error":"Invalid API key"}', undefined, "German")).toThrow("Invalid API key");
  expect(() => libre.read("<html>", undefined, "German")).toThrow("address");
  expect(NAMES.every((n) => CODES[n])).toBe(true);
});
