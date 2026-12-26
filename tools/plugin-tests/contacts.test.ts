import { expect, test } from "bun:test";
import { actions, counts, draft, facts, fields, keywords } from "../../plugins/contacts/people.js";
import { load } from "./fake";

// Nobody real.
const ADA = {
  id: "AB12-34:ABPerson", name: "Ada Lovelace", nickname: "", company: "Engines", jobTitle: "Programmer",
  phones: [{ label: "mobile", value: "+44 (20) 7946-0018" }, { label: "", value: "555 0100" }],
  emails: [{ label: "work", value: "ada@example.com" }], urls: [{ label: "", value: "example.com/ada" }],
  addresses: [{ label: "home", value: "12 St James's Square\nLondon" }],
};
const EMPTY = { ...ADA, id: "x y", company: "", jobTitle: "", phones: [], emails: [], urls: [], addresses: [] };
const flat = (c: any) => (actions(c) as any[]).flatMap((g) => g.actions);

test("a contact is called, messaged, emailed, opened and copied", () => {
  expect(flat(ADA).filter((a) => a.target).map((a) => a.target)).toEqual(["addressbook://AB12-34:ABPerson", "tel:+442079460018", "tel:5550100", "sms:+442079460018", "sms:5550100", "mailto:ada@example.com", "https://example.com/ada"]);
  expect(flat(ADA).filter((a) => a.kind === "Copy").map((a) => a.content)).toEqual(["Ada Lovelace", "+44 (20) 7946-0018", "555 0100", "ada@example.com", "example.com/ada", "12 St James's Square, London"]);
  const chords = flat(ADA).map((a) => a.shortcut).filter(Boolean);
  expect(new Set(chords).size).toBe(chords.length);
  // One with only a name, and an id that isn't Contacts'.
  expect(flat(EMPTY).map((a) => a.title)).toEqual(["Copy Name"]);
  expect(facts(EMPTY)).toEqual([]);
  expect(keywords(ADA)).toContain("+442079460018");
});

test("what a contact holds can't add to a link", () => {
  const odd = { ...ADA, phones: [{ label: "", value: "1?body=x" }, { label: "", value: "ask Tim" }], emails: [{ label: "", value: "a@b.c?bcc=d@e.f" }], urls: [{ label: "", value: "javascript:alert(1)" }] };
  expect(flat(odd).filter((a) => a.target).map((a) => a.target).slice(1)).toEqual(["tel:1", "sms:1", "mailto:a@b.c%3Fbcc%3Dd@e.f", "https://javascript:alert(1)"]);
});

test("the form's values make a contact", () => {
  const { contact, errors } = draft({ firstName: " Ada ", lastName: "", phone0: "555", phone0Label: "work", phone1: "", email0: "a@b.co", email0Label: "home", url0: "example.com/x", url0Label: "work", city: "London", addressLabel: "home" });
  expect(errors).toEqual({});
  expect(contact).toMatchObject({ firstName: "Ada", phones: [{ label: "work", value: "555" }], emails: [{ label: "home", value: "a@b.co" }], urls: [{ label: "work", value: "https://example.com/x" }], addresses: [{ label: "home", city: "London" }] });
  expect(draft({ company: "Acme", addressLabel: "home" }).contact.addresses).toEqual([]);
});

test("it says which field is wrong", () => {
  const wrong = (values: any) => Object.keys(draft({ company: "x", ...values }).errors);
  expect(wrong({ company: " " })).toEqual(["firstName"]);
  for (const email of ["ada", "ada@", "a b@c.de", "a@b", "a@b."]) expect(wrong({ email0: "", email1: email })).toEqual(["email1"]);
  for (const url of ["example", "https://", "ftp://a.b", "a b.com", "a@b.com"]) expect(wrong({ url0: url })).toEqual(["url0"]);
  for (const url of ["example.com", "http://a.b:80/c?d#e", "www.example.co.uk/"]) expect(wrong({ url0: url })).toEqual([]);
  expect(wrong({ phone0: "none" })).toEqual(["phone0"]);
});

const service = (access: string) => {
  const asked: string[] = [], made: any[] = [], said: string[] = [];
  const { added } = load("contacts", {
    Contacts: { RequestAccess: async () => (asked.push("access"), access), List: async () => (asked.push("list"), [ADA]), Create: async (c: any) => (made.push(c), "new") },
    Toast: { Show: (t: string) => void said.push(t) },
  });
  return { added, asked, made, said };
};

test("nothing is asked until a command opens, and nothing read without access", async () => {
  const s = service("denied");
  expect(s.asked).toEqual([]);
  expect((await s.added.search.render()).emptyView.title).toBe("Can't Read Your Contacts");
  expect((await s.added.create.render()).emptyView.title).toBe("Can't Read Your Contacts");
  expect(s.asked).toEqual(["access", "access"]);
  expect((await service("unsupported").added.search.render()).emptyView.title).toBe("Connect iCloud");
  expect((await service("granted").added.search.render()).items.map((i: any) => i.title)).toEqual(["Ada Lovelace"]);
});

test("filling the last phone brings another, and a new form starts over", async () => {
  const s = service("granted"), form = s.added.create;
  const ids = async () => (await form.render()).fields.map((f: any) => f.id).filter((id: string) => /^phone\d+$/.test(id));
  expect(await ids()).toEqual(["phone0"]);
  expect(form.onChange("phone0", { phone0: "5", email0: "", url0: "" })).toEqual({ reload: true });
  expect(await ids()).toEqual(["phone0", "phone1"]);
  expect(form.onChange("phone0", { phone0: "55", phone1: "", email0: "", url0: "" })).toBeUndefined();
  expect(await form.onSubmit({ firstName: "", phone0: "55" })).toEqual({ reload: true });
  expect((await form.render()).fields[0].error).toBe("Give a name or a company");
  expect(await form.onSubmit({ firstName: "Ada", phone0: "55", phone0Label: "home" })).toEqual({ pop: true });
  expect(s.made.length).toBe(1);
  // A toast is in the plugin's log, which other programs can read.
  expect(s.said).toEqual(["Contact created"]);
  expect(await ids()).toEqual(["phone0"]);
  expect(counts({ phone0: "", phone1: "5" }).phone).toBe(3);
  expect(new Set(fields({ phone: 3, email: 2, url: 1 }, {}).map((f: any) => f.id)).size).toBe(fields({ phone: 3, email: 2, url: 1 }, {}).length);
});
