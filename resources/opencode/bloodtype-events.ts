// Blood Type's ear for MCP Events (https://modelcontextprotocol.io/extensions/events/overview), written
// by Blood Type into its own Quick AI folder beside `bloodtype-mcp.ts`. Blood Type rewrites it on every
// start: edits here don't last.
//
// OpenCode holds every MCP connection and sign-in, follows a server's events across reconnects and
// restarts, and offers that to one caller only: its automations, made by a tool call in a session. So
// each event Blood Type watches is one automation, whose program hands what arrives to the `deliver`
// tool below. That keeps it until Blood Type has taken it, so nothing is lost while Blood Type is closed.
// Making one passes OpenCode's own permission rules, like any tool call.
//
// Blood Type says over plugin RPC what it wants watched and which events it has dealt with, and hears how
// each watch stands and what came:
//   POST /api/rpc/bloodtype.events/sync?location[directory]=<folder>
//   { "input": { "watches": [{ "server", "event", "args" }], "done": ["<key>"], "retry": true } }
// The RPC event `changed` says it's worth asking again.
import { Plugin } from "@opencode/plugin"
import { Rpc } from "@opencode/plugin/rpc"

type Json = null | boolean | number | string | Json[] | { [key: string]: Json }
type Wanted = { server: string; event: string; args: { [key: string]: Json } }
/** A watch that has its automation. Its id is a secret only the automation holds: no model can send events. */
type Watch = Wanted & { automation: string }
/** An event waiting for Blood Type. */
type Kept = Wanted & { watch: string; id: string; at: number; data: Json }
/** A watch on its way to an automation: being made, or refused. */
type Attempt = { state: "starting" } | { state: "failed"; why: string }

/** Events kept while Blood Type is away, at most: the oldest go first. */
const MOST_KEPT = 100
/** How long an answer waits for new watches, so that most are settled in it. */
const PATIENCE_MS = 3000
/** Runs in OpenCode's Code Mode for each event. */
const PROGRAM = "await tools.bloodtype_events.deliver({ watch: input.args.watch, event: input.event })"
const NAME = "Blood Type"

const object = { type: "object", properties: {} } as const

export const BloodTypeEvents = Rpc.define({
  id: "bloodtype.events",
  methods: {
    sync: {
      input: {
        type: "object",
        properties: {
          watches: { type: "array", items: object },
          done: { type: "array", items: { type: "string" } },
          retry: { type: "boolean" },
        },
        required: ["watches", "done", "retry"],
      },
      output: {
        type: "object",
        properties: { watches: { type: "array", items: object }, events: { type: "array", items: object }, session: { type: "string" } },
        required: ["watches", "events"],
      },
    },
    types: {
      input: { type: "object", properties: { server: { type: "string" } }, required: ["server"] },
      output: { type: "object", properties: { events: { type: "array", items: object } }, required: ["events"] },
      errors: {
        failed: { type: "object", properties: { message: { type: "string" } }, required: ["message"] },
      },
    },
  },
  events: { changed: { schema: object } },
})

/** The same for equal watches, whatever the order of their arguments. */
function keyOf(w: Wanted): string {
  const sorted = (v: Json): Json =>
    Array.isArray(v)
      ? v.map(sorted)
      : v !== null && typeof v === "object"
        ? Object.fromEntries(Object.keys(v).sort().map((k) => [k, sorted(v[k]!)]))
        : v
  return JSON.stringify([w.server, w.event, sorted(w.args)])
}

/** Why something failed, in words. OpenCode's own refusals carry only a tag. */
function said(error: unknown): string {
  const { _tag: tag, message } = (error ?? {}) as { _tag?: string; message?: string }
  if (tag === "Permission.DeclinedError") return "you didn't allow it"
  if (tag === "Permission.BlockedError") return "OpenCode's permission rules don't allow it"
  return message || tag || String(error)
}

let calls = 0

export default Plugin.define({
  id: "bloodtype.events",
  async setup(ctx) {
    const attempts = new Map<string, Attempt>()

    // OpenCode keeps one store for all folders, and a Blood Type with another home (a test run) has a folder
    // of its own: neither may drop the other's watches.
    const mine = (key: string) => `${ctx.location.directory}|${key}`

    async function stored<T>(kind: string): Promise<Array<[string, T]>> {
      const prefix = mine(kind)
      const out: Array<[string, T]> = []
      let after: string | undefined
      do {
        const page = await ctx.storage.scan({ prefix, after })
        for (const { key, value } of page.entries) out.push([key.slice(prefix.length), value as T])
        after = page.next
      } while (after !== undefined)
      return out
    }

    // Two watches started at once share the session that the first one makes.
    let finding: Promise<{ id: string; agent: string }> | undefined
    const session = () => (finding ??= findSession().finally(() => (finding = undefined)))

    /** The session the automations belong to, made for the first one and again if the user deleted it. */
    async function findSession(): Promise<{ id: string; agent: string }> {
      const known = (await ctx.storage.get(mine("session"))) as { id: string; agent: string } | undefined
      if (known) {
        const there = await ctx.session.get({ sessionID: known.id as never }).then(() => true, () => false)
        if (there) return known
      }
      const agents = await ctx.agent.list()
      const agent = agents.data.find((a) => a.mode !== "subagent" && !a.hidden)
      if (!agent) throw new Error("OpenCode has no agent to watch events with")
      // Handing an event to Blood Type is no question for the user; watching a server still is. The model
      // doesn't exist: OpenCode tells a session that one of its watches paused, which would have a real
      // one answer, at the user's cost.
      const made = await ctx.session.create({
        title: `${NAME} events`,
        agent: agent.id,
        model: { providerID: "bloodtype", id: "none" },
        location: { directory: ctx.location.directory },
        permissions: [{ action: "bloodtype_events_deliver", resource: "*", effect: "allow" }],
      } as never)
      const fresh = { id: made.id as string, agent: agent.id as string }
      await ctx.storage.set(mine("session"), fresh)
      return fresh
    }

    /** Runs one of OpenCode's own tools as a call in that session. */
    async function run(id: string, input: unknown): Promise<any> {
      const tool = (await ctx.tool.list()).find((t) => t.id === id)
      if (!tool) throw new Error(`OpenCode has no ${id} tool (are automations off, or is it older than 2.4?)`)
      const { id: sessionID, agent } = await session()
      const result = await tool.execute(input, {
        sessionID: sessionID as never,
        agent: agent as never,
        messageID: `msg_bloodtype_${Date.now()}` as never,
        id: `bloodtype_event_${++calls}` as never,
        signal: new AbortController().signal,
        progress: async () => {},
        tool: {
          call: () => {
            throw new Error("nested tool calls aren't offered to Blood Type")
          },
        } as never,
      })
      return result.output
    }

    async function automations() {
      const { id } = await session()
      const listed = await ctx.experimental.automation.list({ sessionID: id as never })
      return new Map(listed.map((a) => [a.id as string, a]))
    }

    async function start(key: string, w: Wanted) {
      attempts.set(key, { state: "starting" })
      const watch = crypto.randomUUID()
      try {
        const made = await run("automation_create", {
          name: `${NAME}: ${w.server} ${w.event}`,
          trigger: { type: "event", server: w.server, event: w.event, args: w.args },
          action: { type: "code", code: PROGRAM, args: { watch } },
        })
        await ctx.storage.set(mine(`watch:${watch}`), { ...w, automation: made.id })
        attempts.delete(key)
      } catch (error) {
        attempts.set(key, { state: "failed", why: said(error) })
      }
    }

    async function stop(id: string, w: Watch) {
      await ctx.experimental.automation.delete({ automationID: w.automation as never }).catch(() => {})
      await ctx.storage.remove(mine(`watch:${id}`))
      for (const [at, kept] of await stored<Kept>("event:")) if (kept.watch === id) await ctx.storage.remove(mine(`event:${at}`))
    }

    async function sync(watches: Wanted[], done: string[], retry: boolean) {
      for (const key of done) await ctx.storage.remove(mine(`event:${key}`))
      const wanted = new Map(watches.map((w) => [keyOf(w), w]))
      for (const key of attempts.keys()) if (!wanted.has(key)) attempts.delete(key)
      const held = await stored<Watch>("watch:")
      const running = held.length > 0 ? await automations() : new Map()
      const states = new Map<string, { state: string; why?: string }>()
      for (const [id, w] of held) {
        const key = keyOf(w)
        const automation = running.get(w.automation)
        const over = automation?.status !== "active"
        if (!wanted.has(key) || states.has(key) || (over && (retry || !automation))) {
          await stop(id, w)
          continue
        }
        // OpenCode pauses a watch the server refuses or ends, and says why.
        states.set(key, over ? { state: "failed", why: automation.lastOutput ?? "OpenCode stopped watching" } : { state: "on" })
      }
      const starting: Promise<void>[] = []
      for (const [key, w] of wanted) {
        const attempt = attempts.get(key)
        if (states.has(key) || attempt?.state === "starting" || (attempt && !retry)) continue
        starting.push(start(key, w))
      }
      if (starting.length > 0) {
        let answered = false
        // A permission question may take the user a while: each that settles later says so.
        const all = Promise.all(starting.map((one) => one.then(() => void (answered && changed()))))
        await Promise.race([all, new Promise((r) => setTimeout(r, PATIENCE_MS))])
        answered = true
      }
      const known = (await ctx.storage.get(mine("session"))) as { id: string } | undefined
      return {
        // Where OpenCode's permission questions about the watches wait.
        ...(known && { session: known.id }),
        watches: [...wanted].map(([key, w]) => ({ ...w, ...(states.get(key) ?? attempts.get(key) ?? { state: "on" }) })),
        events: (await stored<Kept>("event:")).map(([key, kept]) => ({ ...kept, key })),
      }
    }

    // One at a time, so two answers never make the same watch twice.
    let last: Promise<unknown> = Promise.resolve()
    function inTurn<T>(work: () => Promise<T>): Promise<T> {
      const next = last.then(work, work)
      last = next.catch(() => {})
      return next
    }

    const rpc = await ctx.rpc.register(BloodTypeEvents, {
      sync: async (input) => {
        const { watches, done, retry } = input as { watches: Wanted[]; done: string[]; retry: boolean }
        return inTurn(() => sync(watches, done, retry)) as never
      },
      types: async (input, context) => {
        try {
          return (await run("opencode_list_mcp_events", input)) as never
        } catch (error) {
          return context.error("failed", said(error), { message: said(error) })
        }
      },
    })
    const changed = () => rpc.events.emit("changed", {})

    let arrivals = 0
    await ctx.tool.transform((editor) => {
      editor.namespace({ name: "bloodtype_events", description: "Blood Type's own plumbing for MCP events. Never call it." })
      editor.add({
        name: "deliver",
        description: "Hands an MCP event to Blood Type. Only Blood Type's automations can.",
        input: { type: "object", properties: { watch: { type: "string" }, event: object }, required: ["watch", "event"] },
        output: object,
        options: { namespace: "bloodtype_events", codemode: true },
        execute: async (input: unknown) => {
          const { watch: id, event } = input as { watch: string; event: { id: string; timestamp: string; data: Json } }
          const watch = (await ctx.storage.get(mine(`watch:${id}`))) as Watch | undefined
          if (!watch) throw new Error("Blood Type isn't watching this")
          const { automation: _, ...wanted } = watch
          const kept: Kept = { ...wanted, watch: id, id: event.id, at: Date.parse(event.timestamp) || Date.now(), data: event.data }
          // Sorts by when it came.
          await ctx.storage.set(mine(`event:${Date.now()}-${String(++arrivals).padStart(9, "0")}`), kept as never)
          const waiting = await stored<Kept>("event:")
          for (const [old] of waiting.slice(0, -MOST_KEPT)) await ctx.storage.remove(mine(`event:${old}`))
          await changed()
          return { output: {}, content: "handed over" } as never
        },
      } as never)
    })

    // A server that wasn't connected yet is tried again once it is, and a watch OpenCode paused is
    // noticed by the note it leaves in the session.
    const stopping = new AbortController()
    void (async () => {
      for await (const event of ctx.event.subscribe({ signal: stopping.signal } as never)) {
        const { type, data } = event as { type: string; data: any }
        if (type === "mcp.status.changed") {
          const again = [...attempts].filter(([key, a]) => a.state === "failed" && JSON.parse(key)[0] === data.server)
          for (const [key] of again) attempts.delete(key)
          if (again.length > 0) await changed()
        } else if (type === "session.inbox.enqueued") {
          const known = (await ctx.storage.get(mine("session"))) as { id: string } | undefined
          if (known && data.sessionID === known.id) await changed()
        }
      }
    })().catch(() => {})
    return () => stopping.abort()
  },
})
