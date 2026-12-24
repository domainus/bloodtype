import { getPreferenceValues, LaunchProps, LocalStorage, showToast, Toast } from "@raycast/api";

interface Preferences {
  language: "en" | "fr";
  loud: boolean;
  punctuation: string;
}

// Read as the module loads, which Raycast allows.
const { language, loud, punctuation } = getPreferenceValues<Preferences>();
const HELLO = { en: "Hello", fr: "Bonjour" };

export default async function Command(props: LaunchProps<{ arguments: { name: string } }>) {
  const greeting = `${HELLO[language]} ${props.arguments.name || "world"}${punctuation}`;
  const count = Number((await LocalStorage.getItem<number>("greetings")) ?? 0) + 1;
  await LocalStorage.setItem("greetings", count);
  await showToast({ style: Toast.Style.Success, title: loud ? greeting.toUpperCase() : greeting, message: `Greeting ${count}` });
}
