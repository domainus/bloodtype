import { Action, ActionPanel, Color, Grid } from "@raycast/api";
import { Component, lazy, Suspense } from "react";

const COLOURS = { Red: Color.Red, Sea: { light: "#0a84ff", dark: "#64b5ff" } };

const Shapes = lazy(() => import("./shapes"));

/** Shows what went wrong below it in place of its children. */
class Boundary extends Component<{ children?: any }, { error: Error | null }> {
  state = { error: null as Error | null };
  static getDerivedStateFromError(error: Error) {
    return { error };
  }
  render() {
    return this.state.error ? <Grid.Item title={this.state.error.message} content={{ color: Color.Red }} /> : this.props.children;
  }
}

function Broken(): any {
  throw new Error("No such colour");
}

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
      <Boundary>
        <Broken />
      </Boundary>
      <Suspense>
        <Shapes />
      </Suspense>
    </Grid>
  );
}
