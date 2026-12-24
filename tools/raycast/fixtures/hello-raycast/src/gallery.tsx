import { Action, ActionPanel, Color, Grid } from "@raycast/api";

const COLOURS = { Red: Color.Red, Sea: { light: "#0a84ff", dark: "#64b5ff" } };

export default function Command() {
  return (
    <Grid columns={4} inset={Grid.Inset.Medium} aspectRatio="3/2">
      <Grid.Section title="Colours">
        {Object.entries(COLOURS).map(([name, color]) => (
          <Grid.Item
            key={name}
            title={name}
            content={{ color }}
            actions={
              <ActionPanel>
                <Action.CopyToClipboard content={name} />
              </ActionPanel>
            }
          />
        ))}
      </Grid.Section>
    </Grid>
  );
}
