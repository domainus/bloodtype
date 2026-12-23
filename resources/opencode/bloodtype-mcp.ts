// Blood Type's bridge into OpenCode, written by Blood Type into its own Quick AI folder
// (<data>/ai/workspace/.opencode/plugins/bloodtype-mcp.ts). OpenCode loads plugins from any
// `.opencode/plugins/` folder, so this loads only where Blood Type works and the user's own OpenCode
// config is untouched. Blood Type rewrites it on every start: edits here don't last.
//
// It lets Blood Type call one MCP tool with no model, through OpenCode, which keeps every connection
// and sign-in. OpenCode has no HTTP route for that, so this plugin offers one over plugin RPC:
//   POST /api/rpc/bloodtype.mcp/call?location[directory]=<folder>
//   { "input": { "sessionID": "ses_…", "agent"?: "…", "tool": "<server>_<tool>", "args": {…} } }
// The call runs the tool's own `execute` with a context naming a Blood Type-owned session: the path a
// model's call takes (anomalyco/opencode packages/core/src/tool/mcp.ts), so OpenCode's permission
// rules run as usual and any ask shows in that session.
import { Plugin } from "@opencode/plugin"
import { Rpc } from "@opencode/plugin/rpc"

export const BloodTypeMcp = Rpc.define({
  id: "bloodtype.mcp",
  methods: {
    call: {
      input: {
        type: "object",
        properties: {
          sessionID: { type: "string" },
          agent: { type: "string" },
          tool: { type: "string" },
          args: { type: "object" },
        },
        required: ["sessionID", "tool"],
      },
      output: { type: "object", properties: { output: {}, text: { type: "string" } } },
      errors: {
        not_found: { type: "object", properties: { tool: { type: "string" } }, required: ["tool"] },
        failed: { type: "object", properties: { message: { type: "string" } }, required: ["message"] },
      },
    },
  },
  events: {},
})

let calls = 0

export default Plugin.define({
  id: "bloodtype.mcp",
  async setup(ctx) {
    await ctx.rpc.register(BloodTypeMcp, {
      call: async (input, context) => {
        const { sessionID, agent, tool: id, args } = input as {
          sessionID: string
          agent?: string
          tool: string
          args?: Record<string, unknown>
        }
        // MCP tools carry their server as namespace; Blood Type's own and OpenCode's are left out.
        const tool = (await ctx.tool.list()).find((t) => {
          const ns = t.options?.namespace
          return t.id === id && ns !== undefined && ns !== "opencode" && ns !== "bloodtype"
        })
        if (!tool) return context.error("not_found", `OpenCode has no MCP tool ${id}`, { tool: id })
        try {
          const result = await tool.execute(args ?? {}, {
            sessionID: sessionID as never,
            agent: agent as never,
            messageID: `msg_bloodtype_${Date.now()}` as never,
            id: `bloodtype_${++calls}` as never,
            signal: context.signal,
            progress: async () => {},
            tool: {
              call: () => {
                throw new Error("nested tool calls aren't offered to Blood Type")
              },
            } as never,
          })
          const content = ((result as { content?: Array<{ type: string; text?: string }> }).content ?? [])
          const text = content.flatMap((part) => (part.type === "text" && part.text ? [part.text] : [])).join("\n")
          return { output: result.output ?? null, text }
        } catch (error) {
          const message = error instanceof Error ? error.message : String(error)
          return context.error("failed", message, { message })
        }
      },
    })
  },
})
