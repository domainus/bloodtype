import { Action, ActionPanel, Detail, environment, LaunchProps } from "@raycast/api";
import path from "node:path";
import { findPlanet } from "./planets";

export default function Command(props: LaunchProps<{ arguments: { planet: string; unit: string } }>) {
  const planet = findPlanet(props.arguments.planet);
  if (!planet) return <Detail markdown={`No planet is called **${props.arguments.planet}**.`} />;
  const miles = props.arguments.unit === "mi";
  const radius = miles ? `${Math.round(planet.radiusKm / 1.609)} mi` : `${planet.radiusKm} km`;
  return (
    <Detail
      markdown={`![icon](${path.join(environment.assetsPath, "icon.png")}?raycast-width=48)\n\n${planet.name}: ${radius}`}
      actions={
        <ActionPanel>
          <Action.Paste content={radius} />
        </ActionPanel>
      }
    />
  );
}
