# Security Policy

## Supported versions

Lacrax is pre-1.0: only the latest published `0.x` release receives security fixes.

## Reporting a vulnerability

Please do **not** open a public issue. Use [GitHub private vulnerability reporting](https://github.com/Lacraxx/lacrax/security/advisories/new) and include the version, the steps and the impact as you understand it.

## What counts as a vulnerability

Lacrax's promise in one line: **an agent does alone only what you let it, and for the rest it waits for you**. Whatever breaks it is a vulnerability:

- An action that asked you and runs with no answer, after a denial or after an error.
- A task or an agent that works with fewer questions than you chose for it.
- A `git push` or the publishing of a package that runs without asking you, in any mode but Without asking.
- A permission granted for something other than what was shown.
- A change in a folder that you attached without you allowing it, in any mode but Without asking.
- Text from an agent that manages to run code in the Lacrax window.
- Another program that can answer a permission from outside your Windows account.
- A git hook written by an agent that runs because of Lacrax, which turns hooks off in every git command of its own.
- A hook or a server of one of your agents that runs without you having approved it, or that changed after you did.
- A file of an agent that lets it act without asking, and that Lacrax does not refuse.
- Work of an agent that reaches your folder without you pressing Merge, or that writes over something of yours there.
- A check of a project that runs a command other than the ones you applied, word by word, or that runs by itself without you having turned that on.
- Something of a task that reaches GitHub without you pressing Create PR or Upload, or that is not what the window showed before you pressed it.

What Claude Code or Codex allows through its own settings, without asking, does not go through Lacrax. Codex is told to ask every time, also for the tools that you let pass in your own Codex, and what Lacrax answers in your place depends on how you let the task work. The plugins and apps of Codex are off in the tasks of Lacrax, because some run code without asking.

### How much it does alone

You choose it for each task, for each agent and for the new tasks. Lacrax never raises it by itself.

- **Auto**, where new tasks begin. The agent works without asking you, and its own AI looks at each step before it runs: with Claude Code, its auto mode, and with Codex, its reviewer, which Lacrax asks one step at a time. What that reviewer does not let go on comes to you, and so does everything if it fails or is not there. With Codex, the edits of plain files of the copy need no review, and the tools of a server always ask you. Some models of Claude have no auto mode: with those, it asks as in the next one.
- **Ask for permission.** It asks before changing or running anything. With Codex, the commands that plainly read files of the copy, the skills of its agent or what you attached do not wait.
- **Without asking.** It does everything, also deleting, uploading and publishing, with what your account can do. Nobody looks at it, and what you attached can be changed too. Choose it only if you would let that agent use your computer with nobody in front. Claude Code still asks before deleting what it takes for critical, such as your home folder.
- **Plan only.** It reads and proposes. What it needs to run for that, it asks.

In every mode but Without asking, what takes work out of your computer is asked for each time: `git push`, a pull request or a release with `gh`, and publishing with `npm`, `pnpm`, `yarn`, `bun`, `cargo` or `docker`. Lacrax knows them by the words of the command. Inside of a script or of another shell, only the reviewer can see them.

What you attached is asked for in the same way: any edit in a folder of yours, and any command that names it and does more than plainly read it. With Claude Code also one that only reads, so it is told to look there with its own tools, which do not ask. A command that hides the name of that folder is only seen by the reviewer.

**A reviewer is an AI, and it can be wrong.** It stops what looks dangerous or what you did not ask for, but it is not a wall. A program that it or you let run, such as the tests of a project, can do anything your account can.

"Always allow" leaves that task in Auto from then on, and changes nothing in the others. The commands that you allowed for good before that existed are still allowed, word by word and in their project, until you remove them in Settings, Permissions.

The agents you put together are plugins of Claude Code, and they work with Codex too: there they bring their instructions, their skills and their servers, and their hooks and helpers do not run. The AI that builds one has no tools: it answers with a proposal, and Lacrax writes its files only after you press Create or Apply. Their skills cannot carry anything that grants tools or runs commands. Hooks and servers do run on their own, so you see what they run before saying yes, and if a file of theirs changes, that agent takes no more tasks until you approve it again. Approve one as you would a program: a hook that runs the tests of a project also runs what an agent wrote in them.

### The checks of a project

A project can say how its work is checked: a list of commands, such as its tests. An AI can propose it, or you write it. Nothing in that list runs until you press Apply, and what runs then is exactly what the window showed: a command with a second line or with letters that cannot be seen is refused.

- **They run code that an agent wrote**, with everything your account can do, in the copy of the task and never in your folder. That happens when you press Check or Run, or by itself as each task ends if you turn that on in the project. It is off until you do, and removing the project from Lacrax turns it off again.
- The list is kept in Lacrax and not in the repository, so an agent does not change its own exam. What it can change is what those commands run. When a task touches the script of `package.json` that a check uses, or a file that the command names, the window says it next to the result. A test that it weakens or deletes is a change like any other: look at it before you take the work as good.
- A result is only of the files that were checked. When one of them changes, it no longer counts.
- What an agent ran itself is told as run by it. With the checks that run by themselves, Lacrax runs them all again.
- They go on if you close the window. Quitting stops them, with everything they opened, and so does stopping them, writing to the agent, going back or closing the task. One that takes more than an hour is cut.

### What an AI writes for you

The message of a commit, the title and the text of a PR, and what to avoid after going back can be written by an AI, only when you press its sphere. It is the one you use by default, with its lightest model, which may not be the one that did the task.

- **It only fills the box in.** It has no tools, and nothing is committed, published or sent until you do it.
- **It is shown** what you asked for, what the agent said at the end, the changes, your last commits, what your instructions say of commits, your pull request template and how the checks came out. To know what to avoid, only what was said and done in the attempt you put aside. The `.env` files that git ignores are left out, and of any other only its name goes.
- What it was shown is deleted from `~/.lacrax` as soon as it answers.

## Your data

- Lacrax never asks for, reads or stores your Claude or Codex credentials. It uses the Claude Code and the Codex installed on your PC, each with its own session.
- If you have neither, Lacrax can bring one: when you press Install, it runs `winget install Anthropic.ClaudeCode` or `winget install OpenAI.Codex`, the installer that comes with Windows, and shows that command. By pressing it you accept the terms of that program. winget downloads it from its own company and checks that the file is the one that was published. Then its window opens for you to sign in there.
- When the session of an AI ends, you sign in again in its own window. Then Lacrax sends, once, the messages that had not got through. When you press Update in Your AIs, it runs `claude update`: Claude Code brings its own new version from Anthropic. One that winget installed is brought up to date with `winget upgrade`.
- What an agent reads goes to the company of its AI, through its own program and as always: Anthropic with Claude Code, OpenAI with Codex. In Auto, the reviewer is of that same company: it gets each step and what you asked for.
- A chat with no project works in an empty folder of its own, in `~/.lacrax/chats`, and asks for the rest as you chose, like any task. To give a conversation its title, the first messages you wrote in it are sent once more to the AI that has it, in a request that uses no tools.
- What you attach is yours to choose. A file is copied to `~/.lacrax` with its message, and the agent reads that copy. A folder is not copied: its agent can read all of it without asking, for as long as the conversation lasts, and has to ask to change anything there, in any mode but Without asking.
- What you write to an agent while it works waits in `~/.lacrax` until it reads it, after the action it is on or when it ends. It never answers a permission: what you send while one waits denies it, and the box says so before.
- Tasks, conversations, what you attach and your agents stay on your machine, in `~/.lacrax`. Deleting a conversation removes from there what was said, what you attached to it and, in a chat, the files it wrote. Removing a project from Lacrax leaves its folder, its branches and what was said in its tasks, which are back if you add it again, and forgets the commands that you always allow in it. Claude Code and Codex keep a history of their own, which Lacrax does not touch. Building an agent, or asking for a change in it, sends to the AI you choose for that its files, what was said about it, and what you attached: the text of a file, an image, and of a folder only its README, its `CLAUDE.md` or `AGENTS.md` and the names of what is in it, never through a link. That AI has no tools: it opens nothing by itself. Deleting an agent removes from `~/.lacrax` its files and what you attached to build it; the tasks it did keep the copy they worked with. Asking an AI how a project is checked sends it the names of its files, its README, its `AGENTS.md`, `CLAUDE.md` and `CONTRIBUTING.md`, what says which commands it has (such as `package.json`) and its CI, never a `.env` file. The window shows which ones it opened. That AI has no tools either. What a check says stays in `~/.lacrax`, until you delete its conversation. There are no accounts, no telemetry and no server of ours.
- The copy of each task gets the `.env` files of your project, only where git ignores them. They stay in `~/.lacrax/worktrees` until the task is closed, and the agent reads them without asking, as Claude Code does in your folder.
- Before each message of a task, Lacrax keeps how the files of its copy were, inside the `.git` of your project, under `refs/lacrax`. With that you can go back to before a message, and recover what was put aside. No branch moves, your history does not show them, and a push takes none of them, unless you mirror the whole repository (`git push --mirror`). They leave out the `.env` files that git ignores in your project. When you comment a line of the changes, how its file was then is kept there too, to know later whether that line changed. Discarding the work of a task, or deleting its conversation, removes them. What git ignores and what a command did outside of those files does not go back, and the window says so first.
- Your code leaves your machine through Lacrax in one case: when you create a PR for a task, or upload new work to it. The window says before which branch goes, to which repository, with what words and whether anyone can read it. It uploads only that branch, never over what is already there, and stops if a commit holds a `.env` file that git ignores.
- For that it uses [GitHub CLI](https://cli.github.com), with the session you opened in it: git asks it for the password by itself, and Lacrax never sees it. When you open a closed task of a project that is on GitHub, or Settings, Connections, it asks GitHub CLI whose session it has and, if the task has a PR, whether it is still open. Without GitHub CLI, everything else works the same.
- Settings, General, can copy a diagnosis to paste in an issue: versions, how many projects and tasks there are, and the kind and time of the latest problems. It shows you the whole text first, leaves out the details that could name a folder, and sends nothing by itself.
- To know if there is a new version, Lacrax reads a file from GitHub Releases when it opens and every six hours. It sends nothing about you or your tasks, and it can be turned off in Settings, General.

## Downloads

- Installers are built by GitHub Actions from the tagged commit, and published only in [Releases](https://github.com/Lacraxx/lacrax/releases).
- Each release brings a `SHA256SUMS.txt` written by the same run that built the installer. To check a download, open PowerShell in its folder: `Get-FileHash .\Lacrax_*_x64-setup.exe` has to give the same number.
- An update is installed only if it carries our signature for that exact version. A changed file, or an old one announced as new, is refused.
- They are not signed for Windows yet, so you will see the unknown publisher warning.
