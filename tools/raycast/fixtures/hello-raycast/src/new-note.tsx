import { Action, ActionPanel, Form, popToRoot, showToast, Toast } from "@raycast/api";
import { FormValidation, useForm } from "@raycast/utils";

interface Values {
  title: string;
  due: Date | null;
  colour: string;
  tags: string[];
  pinned: boolean;
}

export default function Command() {
  const { handleSubmit, itemProps } = useForm<Values>({
    initialValues: { title: "", colour: "b" },
    validation: { title: FormValidation.Required },
    async onSubmit(values) {
      const due = values.due ? values.due.toISOString().slice(0, 10) : "never";
      await showToast({ style: Toast.Style.Success, title: `Saved ${values.title}`, message: [values.colour, values.tags.join("+"), due].join(" ") });
      await popToRoot();
    },
  });
  return (
    <Form
      actions={
        <ActionPanel>
          <Action.SubmitForm title="Save Note" onSubmit={handleSubmit} />
        </ActionPanel>
      }
    >
      <Form.Description title="About" text="Notes go nowhere: this is a test." />
      <Form.TextField title="Title" placeholder="What is it?" {...itemProps.title} />
      <Form.DatePicker id="due" title="Due" type={Form.DatePicker.Type.Date} />
      <Form.Separator />
      <Form.Dropdown title="Colour" {...itemProps.colour}>
        <Form.Dropdown.Item title="Amber" value="a" />
        <Form.Dropdown.Item title="Blue" value="b" />
      </Form.Dropdown>
      <Form.TagPicker id="tags" title="Tags" defaultValue={["w"]}>
        <Form.TagPicker.Item title="Home" value="h" />
        <Form.TagPicker.Item title="Work" value="w" />
      </Form.TagPicker>
      <Form.Checkbox id="pinned" label="Pinned" defaultValue={false} />
    </Form>
  );
}
