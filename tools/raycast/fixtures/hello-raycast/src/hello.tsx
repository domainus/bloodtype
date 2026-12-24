import { Action, ActionPanel, Color, Detail, Icon, Keyboard, List, showToast, Toast, useNavigation } from "@raycast/api";
import { usePromise } from "@raycast/utils";
import { useEffect, useState } from "react";
import { loadPlanets, type Planet } from "./planets";

function PlanetDetail({ planet }: { planet: Planet }) {
  const { pop } = useNavigation();
  return (
    <Detail
      navigationTitle={planet.name}
      markdown={`# ${planet.name}\n\n![icon](icon.png)`}
      metadata={
        <Detail.Metadata>
          <Detail.Metadata.Label title="Radius" text={`${planet.radiusKm} km`} />
          <Detail.Metadata.TagList title="Kind">
            <Detail.Metadata.TagList.Item text={planet.kind} color={Color.Blue} />
          </Detail.Metadata.TagList>
          <Detail.Metadata.Separator />
          <Detail.Metadata.Link title="Read" text="Example" target={`https://example.com/${planet.id}`} />
        </Detail.Metadata>
      }
      actions={
        <ActionPanel>
          <Action title="Back" onAction={pop} />
        </ActionPanel>
      }
    />
  );
}

export default function Command() {
  const [kind, setKind] = useState("all");
  const [starred, setStarred] = useState<string[]>([]);
  const [renders, setRenders] = useState(0);
  const { data, isLoading } = usePromise(loadPlanets, [kind]);
  useEffect(() => setRenders((n) => n + 1), []);

  async function star(planet: Planet) {
    setStarred((all) => all.concat(planet.id));
    await showToast({ style: Toast.Style.Success, title: "Starred", message: planet.name });
  }

  const row = (planet: Planet) => (
    <List.Item
      key={planet.id}
      id={planet.id}
      title={planet.name}
      subtitle={planet.kind}
      icon={{ source: Icon.Globe, tintColor: planet.kind === "rocky" ? Color.Orange : "#8e4ec6" }}
      keywords={[planet.kind]}
      accessories={[{ text: `${planet.moons}`, icon: Icon.Moon, tooltip: "Moons" }, ...(starred.includes(planet.id) ? [{ tag: { value: "Starred", color: Color.Yellow } }] : [])]}
      detail={<List.Item.Detail markdown={`**${planet.name}** has ${planet.moons} moons.`} />}
      actions={
        <ActionPanel>
          <Action.Push title="Show Details" icon={Icon.Eye} target={<PlanetDetail planet={planet} />} />
          <Action title="Star" icon={Icon.Star} shortcut={{ modifiers: ["cmd", "opt"], key: "s" }} onAction={() => star(planet)} />
          <ActionPanel.Section title="Share">
            <Action.CopyToClipboard title="Copy Name" content={planet.name} shortcut={Keyboard.Shortcut.Common.Copy} />
            <Action.OpenInBrowser url={`https://example.com/${planet.id}`} />
          </ActionPanel.Section>
        </ActionPanel>
      }
    />
  );

  return (
    <List
      isLoading={isLoading}
      isShowingDetail
      searchBarPlaceholder={`Search planets (${renders})`}
      searchBarAccessory={
        <List.Dropdown tooltip="Kind" storeValue onChange={setKind}>
          <List.Dropdown.Item title="All" value="all" />
          <List.Dropdown.Section title="Kinds">
            <List.Dropdown.Item title="Rocky" value="rocky" icon={Icon.Circle} />
            <List.Dropdown.Item title="Giants" value="giant" />
          </List.Dropdown.Section>
        </List.Dropdown>
      }
    >
      <List.EmptyView title="No planets" icon={Icon.MagnifyingGlass} />
      <List.Section title="Planets" subtitle={`${data?.length ?? 0}`}>
        {data?.map(row)}
      </List.Section>
    </List>
  );
}
