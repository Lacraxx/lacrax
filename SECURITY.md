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
- A microphone that is on without the wave in sight, or anything you said that leaves your computer before you send it.
- Another program that can answer a permission from outside your Windows account.
- A git hook written by an agent that runs because of Lacrax, which turns hooks off in every git command of its own.
- A hook or a server of one of your agents that runs without you having approved it, or that changed after you did.
- A file of an agent that lets it act without asking, and that Lacrax does not refuse.
- A file of yours that Lacrax itself changes, puts back or deletes: going back to before a message only moves what the agent changed, bringing the work of a copy only adds what was done in it, and neither deleting a conversation nor removing a project takes anything out of your folder.
- A `.env` file that git ignores, changed without asking you by an edit or by a command that names it, in any mode but Without asking.
- A check of a project that runs a command other than the ones you applied, word by word, or that runs by itself without you having turned that on.

What Claude Code or Codex allows through its own settings, without asking, does not go through Lacrax. Codex is told to ask every time, also for the tools that you let pass in your own Codex, and what Lacrax answers in your place depends on how you let the task work. The plugins and apps of Codex are off in the tasks of Lacrax, because some run code without asking.

### How much it does alone

You choose it for each task, for each agent and for the new tasks. Lacrax never raises it by itself.

- **Auto**, where new tasks begin. The agent works without asking you, and its own AI looks at each step before it runs: with Claude Code, its auto mode, and with Codex, its reviewer, which Lacrax asks one step at a time. What that reviewer does not let go on comes to you, and so does everything if it fails or is not there. With Codex, the edits of plain files of the project need no review, and the tools of a server always ask you. Some models of Claude have no auto mode: with those, it asks as in the next one.
- **Ask for permission.** It asks before changing or running anything, but not before looking.
- **Without asking.** It does everything, also deleting, uploading and publishing, with what your account can do. Nobody looks at it, and what you attached can be changed too. Choose it only if you would let that agent use your computer with nobody in front. Claude Code still asks before deleting what it takes for critical, such as your home folder.
- **Plan only.** It reads and proposes. What it needs to run for that, and does more than look, it asks.

**Looking never asks, in any mode**: reading and searching in the project, in the skills of its agent or in what you attached, the state of git, the hour, what is open in your computer, or the version of a program. Lacrax has a short list of commands that do only that, and any command that is not plainly one of them asks as its mode says. Claude Code has its own list too, for the rest of its tools. In Auto, git is not in the list of Lacrax.

In every mode but Without asking, what takes work out of your computer is asked for each time: `git push`, a pull request or a release with `gh`, and publishing with `npm`, `pnpm`, `yarn`, `bun`, `cargo` or `docker`. Lacrax knows them by the words of the command. Inside of a script or of another shell, only the reviewer can see them.

What you attached is asked for in the same way: any edit in a folder of yours, and any command that names it and does more than plainly read it. With Claude Code also one that only reads, if it is not in PowerShell, so it is told to look there with its own tools, which do not ask. A command that hides the name of that folder is only seen by the reviewer.

**A reviewer is an AI, and it can be wrong.** It stops what looks dangerous or what you did not ask for, but it is not a wall. A program that it or you let run, such as the tests of a project, can do anything your account can.

"Always allow" leaves that task in Auto from then on, and changes nothing in the others. The commands that you allowed for good before that existed are still allowed, word by word and in their project, until you remove them in Settings, Permissions.

The agents you put together are plugins of Claude Code, and they work with Codex too: there they bring their instructions, their skills and their servers, and their hooks and helpers do not run. The AI that builds one has no tools: it answers with a proposal, and Lacrax writes its files only after you press Create or Apply. Their skills cannot carry anything that grants tools or runs commands. Hooks and servers do run on their own, so you see what they run before saying yes, and if a file of theirs changes, that agent takes no more tasks until you approve it again. Approve one as you would a program: a hook that runs the tests of a project also runs what an agent wrote in them.

### Your folder

A task works in the folder of your project, on the branch that you have open, as an agent in your editor does. If another agent is at work there, the new one works in a copy, and what it did gets to your folder as soon as it ends.

- **The copy** is in `~/.lacrax/copies`, and goes away when the work of its agent is in your folder. It has your files as they were a moment before, also those with no commit, and with them your `node_modules`, your `.env` files and what you tell to your AI only in this computer (`.claude`, `.codex` and `CLAUDE.local.md`), so that it has the same rules and permissions as in your folder. Nothing in it is a link back to your folder, and its git has no remote: nothing can be uploaded from there. In your folder its agent only reads: Lacrax refuses any change there, and any command that names it, and tells it to use its copy. Only in Without asking nobody looks at that.
- **What it did comes all at once or not at all**, on top of what you or the other agent did meanwhile. What you have ready for a commit stays ready. If two changed the same lines, its own AI puts them together in the copy, and if it cannot, the window tells you and your folder stays as it was.
- **What git ignores stays in the copy and is lost with it**, but for the `.env` files, those of your AI, and the files that the agent wrote with its own tools. None of them is ever deleted from your folder. A new file over 50 MB or a new folder with a git of its own comes too, unless there is something else in its place: then nothing comes, and the window tells you.
- A commit, a push, a pull request or another branch need your folder: a task that is asked for one of them waits for the other agent to end. So does one in a project with no commits, with submodules, or that does not fit on the disk, and any with a Git older than 2.45.

- **It is told that what it did not change is yours**, and not to reset, restore, clean or stash it. It is told to commit, change branch, upload or publish only if you ask for it, and to put in a commit only the files that it changed. That is what its instructions say, and an AI can get it wrong: the reviewer and your permissions are what stops it.
- **You can go back** to before any message. Only the files that the agent changed go back, each one to how it was, and what you have ready for a commit stays ready. A commit that is already made stays. If others changed those same files since then, Lacrax refuses instead of undoing it.
- **What git ignores cannot come back**, such as a local database, nor a file over 50 MB that git does not know yet. In a folder without git that holds more than 1 GB, the largest files stay out too. That is why a `.env` file that git ignores is asked for before it is changed, also in Auto: any edit of it, and any command that names it and does more than plainly read it. Inside of a script, only the reviewer can see it.
- What a command changed while the agent worked counts as its own. If you save a file of yours at that same moment, it can be told as changed by it, and going back would take your change away too. The window shows which files go back before you say yes, and what is put aside can be recovered.

### The checks of a project

A project can say how its work is checked: a list of commands, such as its tests. An AI can propose it, or you write it. Nothing in that list runs until you press Apply, and what runs then is exactly what the window showed: a command with a second line or with letters that cannot be seen is refused.

- **They run code that an agent wrote**, with everything your account can do, in the folder of the project. That happens when you press Check or Run, or by itself as each task ends if you turn that on in the project. It is off until you do, and removing the project from Lacrax turns it off again.
- The list is kept in Lacrax and not in the repository, so an agent does not change its own exam. What it can change is what those commands run. When a task touches the script of `package.json` that a check uses, or a file that the command names, the window says it next to the result. A test that it weakens or deletes is a change like any other: look at it before you take the work as good.
- A result is only of the files that were checked. When one of them changes, it no longer counts.
- What an agent ran itself is told as run by it. With the checks that run by themselves, Lacrax runs them all again.
- They go on if you close the window. Quitting stops them, with everything they opened, and so does stopping them, writing to the agent, going back or deleting the conversation. One that takes more than an hour is cut.

### What an agent leaves running

An agent can start a server, or something long, and answer while that goes on. Its task ends, and the details of the task show what is running, where it is and since when, with a button that stops it.

- It was asked for, or not, as any other command of that agent, and it can do what your account can.
- It goes on if you close the window, if you ask for something else or if another AI takes the conversation. Stopping it, deleting the conversation, removing the project and quitting Lacrax end it, with everything it opened.
- Lacrax knows only of the commands that Claude Code says it has in the background. One that an agent opens apart, in a window of its own or through another program, is not in that list, and goes on until it ends or you close it. With Codex nothing stays: what it runs ends with its turn.

### What an AI writes for you

After going back, what to avoid the next time can be proposed by an AI, only when you press its sphere. It is the one you use by default, with its lightest model, which may not be the one that did the task.

- **It only writes in the box.** It has no tools, and nothing is sent until you do it.
- **It is shown** only what was said and done in the attempt you put aside.
- What it was shown is deleted from `~/.lacrax` as soon as it answers.

### Your voice

You can speak instead of typing: press the microphone of a box, or Ctrl and M. What you say is written down on your computer, and none of it is sent anywhere until you send the message, as text.

- **The microphone is on only while you see the wave.** Stopping, sending, Escape and leaving that page turn it off. The sound is never saved: it is forgotten as soon as it is written. If what understands you is still on its way, it waits for it in memory, and goes away with the page or with Lacrax.
- **Nothing is sent by itself**, and speaking never allows nor denies anything: a permission is still a button.
- **What understands you comes from two places**, 500 MB in all: its engine, [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp) 0.6.0, from its releases on GitHub, and its model, [Nemotron Labs Unified ASR](https://huggingface.co/handy-computer/nemotron-labs-unified-asr-0.6b-gguf) of NVIDIA, from Hugging Face. The installer brings them, or Lacrax by itself when it opens if they are missing. Each one is an exact file: Lacrax knows its SHA-256, and throws away whatever else comes. They go to `~/.lacrax/voice`, and uninstalling Lacrax removes that folder.
- That engine runs apart from Lacrax, with what your account can do. It closes after five minutes with nobody speaking.
- To write the names of your projects as you do, they are told to that engine, on your computer.

## Your data

- Lacrax never asks for, reads or stores your Claude or Codex credentials. It uses the Claude Code and the Codex installed on your PC, each with its own session.
- If you add another account of Claude or of Codex, its program keeps it in a folder of its own, in `~/.lacrax/accounts`, and you sign in to it in its window, as with the first one. That folder has its session, its settings and its conversations: it belongs to Claude Code or to Codex, and Lacrax does not open what is in it. When you remove that account, Lacrax closes the window where you were signing in to it, if there is one, asks its program to sign out and then deletes the folder. What you said with it stays in Lacrax.
- If you have neither, Lacrax can bring one: when you press Install, it runs `winget install Anthropic.ClaudeCode` or `winget install OpenAI.Codex`, the installer that comes with Windows, and shows that command. By pressing it you accept the terms of that program. winget downloads it from its own company and checks that the file is the one that was published. Then its window opens for you to sign in there.
- When the session of an AI ends, you sign in again in its own window. Then Lacrax sends, once, the messages that had not got through. When you press Update in Your AIs, it runs `claude update`: Claude Code brings its own new version from Anthropic. One that winget installed is brought up to date with `winget upgrade`.
- What an agent reads goes to the company of its AI, through its own program and as always: Anthropic with Claude Code, OpenAI with Codex. In Auto, the reviewer is of that same company: it gets each step and what you asked for.
- A chat with no project works in an empty folder of its own, in `~/.lacrax/chats`, and asks for the rest as you chose, like any task. To give a conversation its title, the first messages you wrote in it are sent once more to the AI that has it, in a request that uses no tools.
- If you choose another AI halfway through a conversation, that one is sent all that was said in it, with the commands that were run and the files that were changed, by their names, and it can open what you had attached: from then on, the company behind each of the two has it. The window says so before you send. What a file had in it, or what a command answered, is not sent.
- What you attach is yours to choose. A file is copied to `~/.lacrax` with its message, and the agent reads that copy. A folder is not copied: its agent can read all of it without asking, for as long as the conversation lasts, and has to ask to change anything there, in any mode but Without asking.
- What you write to an agent while it works waits in `~/.lacrax` until it reads it, after the action it is on or when it ends. It never answers a permission: what you send while one waits denies it, and the box says so before.
- Tasks, conversations, what you attach and your agents stay on your machine, in `~/.lacrax`. Deleting a conversation removes from there what was said, what you attached to it and, in a chat, the files it wrote. Removing a project from Lacrax leaves its folder and what was said in its tasks, which are back if you add it again, and forgets the commands that you always allow in it. Claude Code and Codex keep a history of their own, which Lacrax does not touch. Building an agent, or asking for a change in it, sends to the AI you choose for that its files, what was said about it, and what you attached: the text of a file, an image, and of a folder only its README, its `CLAUDE.md` or `AGENTS.md` and the names of what is in it, never through a link. That AI has no tools: it opens nothing by itself. Deleting an agent removes from `~/.lacrax` its files and what you attached to build it; the tasks it did keep the copy they worked with. Asking an AI how a project is checked sends it the names of its files, its README, its `AGENTS.md`, `CLAUDE.md` and `CONTRIBUTING.md`, what says which commands it has (such as `package.json`) and its CI, never a `.env` file. The window shows which ones it opened. That AI has no tools either. What a check says stays in `~/.lacrax`, until you delete its conversation. There are no accounts, no telemetry and no server of ours.
- The `.env` files of your project stay where they are. Lacrax only makes a copy of them for a second agent in the same folder, in the copy where it works, and deletes it with it. If you go back to before what it did there, those that it changed wait with its conversation, to recover them. The agent reads them without asking, as Claude Code does in your folder.
- Before each message of a task, Lacrax keeps how the files of your project were, inside its own `.git`, under `refs/lacrax`: also those with no commit yet. If the folder does not use git, that is kept in `~/.lacrax/git` instead, and goes to its `.git` the day it has one. Its `.env` files are not in it, nor what is made again, such as `node_modules`. With that you can go back to before a message, and recover what was put aside. No branch moves, your history does not show them, and a push takes none of them, unless you mirror the whole repository (`git push --mirror`). They leave out the `.env` files that git does not know, what it ignores and any new file over 50 MB. When you comment a line of the changes, how its file was then is kept there too, to know later whether that line changed. Deleting its conversation removes them, and the copy where it worked if there is one. What git ignores and what a command did outside of those files does not go back, and the window says so first.
- Lacrax itself never uploads your code. When you ask an agent to commit, push or open a pull request, it does it with your own git and [GitHub CLI](https://cli.github.com), with the session you opened in them, and each push and each pull request is asked for first, in every mode but Without asking. In Settings, Connections, Lacrax asks GitHub CLI whose session it has, and never sees your password.
- Settings, General, can copy a diagnosis to paste in an issue: versions, how many projects and tasks there are, and the kind and time of the latest problems. It shows you the whole text first, leaves out the details that could name a folder, and sends nothing by itself.
- To know if there is a new version, Lacrax reads a file from GitHub Releases when it opens and every six hours. It sends nothing about you or your tasks, and it can be turned off in Settings, General.
- If the voice is not on your computer, it brings it from GitHub and Hugging Face when it opens, as said in Your voice. It sends nothing about you either.

## Downloads

- Installers are built by GitHub Actions from the tagged commit, and published only in [Releases](https://github.com/Lacraxx/lacrax/releases).
- Each release brings a `SHA256SUMS.txt` written by the same run that built the installer. To check a download, open PowerShell in its folder: `Get-FileHash .\Lacrax_*_x64-setup.exe` has to give the same number.
- An update is installed only if it carries our signature for that exact version. A changed file, or an old one announced as new, is refused.
- They are not signed for Windows yet, so you will see the unknown publisher warning.
