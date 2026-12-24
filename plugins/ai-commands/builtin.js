// The ready-made commands. An edit answers with the new text alone, so it can replace the selection.

const EDITOR = "You edit text. Answer with the edited text only: no preface, no notes, no quotation marks or code fence around it. Keep the language, the line breaks and the formatting of the original, and leave names, links and code as they are.";
const READER = "You help someone understand what they are reading. Answer in short Markdown, starting with the answer itself.";
const CODER = "You are a careful senior programmer. Answer in short Markdown and quote only the lines you talk about.";

/**
 * @typedef {{ id: string, name: string, icon: string, prompt: string, instructions: string, model: string, output: "show" | "paste", keywords?: string[] }} AiCommand
 */

/** @param {string} id @param {string} name @param {string} icon @param {string} instructions @param {string} prompt @param {string[]} [keywords] @returns {AiCommand} */
const make = (id, name, icon, instructions, prompt, keywords) => ({ id, name, icon, instructions, prompt, model: "", output: "show", keywords });

/** @type {AiCommand[]} */
module.exports = [
    make("improve", "Improve Writing", "wand-sparkles", EDITOR, "Make this read better: clearer sentences, better word choice, no repetition. Keep its meaning, its tone and about its length.\n{selection}", ["rewrite", "polish"]),
    make("fix", "Fix Spelling and Grammar", "spell-check", EDITOR, "Correct the spelling, grammar and punctuation. Change nothing that is already correct.\n{selection}", ["proofread", "correct"]),
    make("shorter", "Make Shorter", "fold-vertical", EDITOR, "Say the same in about half the words. Keep every fact that matters.\n{selection}", ["shorten", "condense"]),
    make("longer", "Make Longer", "unfold-vertical", EDITOR, "Develop this to about twice its length by spelling out what it already says. Add no facts of your own.\n{selection}", ["expand"]),
    make("professional", "Change Tone to Professional", "briefcase", EDITOR, "Rewrite this in a professional tone: polite, precise and to the point, without stiffness.\n{selection}", ["formal"]),
    make("friendly", "Change Tone to Friendly", "smile", EDITOR, "Rewrite this in a friendly tone: warm and relaxed, as to a colleague you like.\n{selection}", ["casual", "warm"]),
    make("confident", "Change Tone to Confident", "megaphone", EDITOR, "Rewrite this in a confident tone: direct statements, active verbs, no hedging. Promise nothing it doesn't already promise.\n{selection}", ["assertive"]),
    make("explain", "Explain Simply", "lightbulb", READER, "Explain this in plain words to someone new to the subject. Use an everyday comparison if it helps.\n{selection}", ["eli5", "simple"]),
    make("summarize", "Summarize", "list", READER, "Summarize this: one sentence with the main point, then at most five bullets with what else matters.\n{selection}", ["tldr", "summary"]),
    make("explain-code", "Explain Code", "code-xml", CODER, "Explain what this code does, then how it does it step by step, then anything surprising in it.\n{selection}", ["programming"]),
    make("bugs", "Find Bugs", "bug", CODER, "Look for bugs in this code. For each one give the line, what goes wrong and when, and a fix; the worst first. If you find none, say so and invent none.\n{selection}", ["review", "code"]),
    make("translate", "Translate to…", "languages", EDITOR.replace("Keep the language, the", "Keep the"), "Translate this into {argument name=\"Language\"}. Make it sound natural to a native reader.\n{selection}", ["language"]),
];
