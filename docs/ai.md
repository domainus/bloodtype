# Quick AI, the chat window, and Blood Type as an MCP server

Quick AI answers through an AI program on your computer, under your own sign-in to it. This page covers
which program that is, and what goes past one question: the chat window, branches, projects, memory, and
other AI apps using Blood Type.

## The program that answers

| Program | Command it needs | |
| --- | --- | --- |
| [OpenCode](https://opencode.ai) | `opencode` | What a new install asks with. The only one with your MCP servers and Blood Type's own tools |
| Claude Code | `claude` | |
| Codex | `codex` | |
| Antigravity | `agy` | |

**Choose AI Program** in the launcher changes it, as does ⌘P in Quick AI, the model menu of the chat window
and `bloodtype ai engine claude`. Only an installed program can be chosen. Each keeps its own model, and ⌘P
lists the models of the one in use. A chat stays readable whichever is chosen; going on with it in another
program sends what was said so far along with the question.

Blood Type runs the program's own command. It holds no key and no sign-in, so what you pay is what that
program's plan says. Claude Code, Codex and Antigravity may read the files you attach and search the web.
They are started so that they can't change files or load your own MCP servers. Codex can still run commands in
its sandbox, which only lets it read.
Their own command lists these chats too (`claude --resume`), as each keeps its own history.

## The chat window

**AI Chat Window** in the launcher opens it, as does **Continue in Chat Window** (⌘O) in Quick AI and
`bloodtype ai window`. It shows the same chat Quick AI does. While it is open, summoning Quick AI keeps
that chat however old it is.

| Keys | |
| --- | --- |
| ↵, ⇧↵ | send, start a new line |
| ⌘N, ⌘F, ⌘P | new chat, search chats, pick a model |
| ⌘. | stop the answer |
| ⌘, | Personalization |
| esc, ⌘W | put away what floats, close the window |

- Right-click a chat in the sidebar, or press ⋯, to pin, rename, move or delete it, or to export it as
  Markdown. Exports go to Downloads.
- A question sent while an answer comes in waits its turn; × takes it back. After an answer that was
  stopped or failed the waiting ones stay until you press ↵ on an empty field.
- The pin in the toolbar keeps the window over others (macOS). On Linux the desktop's own window menu does
  that.

## Branches

The pencil under a question asks it in other words. The branch mark under an answer goes on from there.
Both make a new chat with everything before that point and leave the old one as it is. Where a question has
several versions, ‹ 2/3 › under it moves between them.

## Projects

A project is a group of chats with its own instructions, files and model. The files are copied into Blood
Type's data folder. A project's instructions and files are sent to the model as a chat of the project
begins, so a chat that has already begun keeps what it was given. Deleting a project keeps its chats.

## Instructions and memory

Personalization, at the foot of the sidebar, has both.

**Instructions** are your own words for every chat.

**Memory** is off until you turn it on. While it is on, every fact in it is sent to the model you chose,
with your chats. The model can suggest a fact; nothing is kept until you press Remember. The facts are lines
in one plain file, `ai/memory.md` in Blood Type's data folder: edit or delete it as you like. Turning memory off
keeps the file and stops sending it.

AI Commands and `bloodtype ai ask --bare` never get instructions or memory.

## MCP servers from another app

Personalization → MCP Servers → **Import…** reads the `mcpServers` JSON of Claude Code, Cursor or Raycast and
adds those servers to OpenCode's configuration (`~/.config/opencode/opencode.json`, or your `.jsonc`). It
shows each command or address first, with the names of its variables and headers but not their values.
Comments and settings already there stay, and a server OpenCode has by that name is left as it is.

```sh
bloodtype ai servers import ~/mcp.json         # shows what it would add
bloodtype ai servers import ~/mcp.json --yes   # adds it
```

## Blood Type as an MCP server

`bloodtype mcp` offers Blood Type's commands as tools to any MCP client, over standard input and output.
Blood Type has to be running; if it isn't, each call says so.

Claude Code:

```sh
claude mcp add bloodtype -- bloodtype mcp
```

Cursor (`~/.cursor/mcp.json`) and others that read the same shape:

```json
{ "mcpServers": { "bloodtype": { "command": "bloodtype", "args": ["mcp"] } } }
```

OpenCode needs no setup: Quick AI's chats have these tools already. To have them in OpenCode elsewhere:

```json
{ "mcp": { "servers": { "bloodtype": { "type": "local", "command": ["bloodtype", "mcp"] } } } }
```

If the client can't find `bloodtype`, give the full path that `which bloodtype` prints.

The tools are the ones Quick AI's model has, with the same limits: nothing reads the screen, and no secret is
given out. Tools that only read are marked read-only, and those that delete, overwrite or reset
something are marked destructive, so a client can ask you first. The rest change something but lose nothing.
