# User guide

On a Mac, use `⌘` where this guide says `Ctrl`. Press `F1` in the app for all shortcuts.

## Projects

The first screen lists your projects. **New project** starts an empty one, and **Import .qdpx** takes one from another program. The sample study shows every feature with invented data.

Everything is saved as you work. The menu with the project's name, at the top left, holds export, reports, backups and settings.

## Sources

Add files in **Read** with `Ctrl+O` or drop them on the window: `.docx`, `.pdf`, `.txt`, `.rtf`, `.srt`, `.vtt`, pictures, sound and film. The app stores its own copy.

- **Transcripts of recordings:** open the recording's menu and choose Add a transcript file. Subtitle files bring their times. In other transcripts, play the recording, put the cursor on a line and press `Ctrl+J` to mark its time.
- **Edit a text:** `Ctrl+E`. Codes stay on their words.
- **Replace names:** in the source's menu. Coding stays in place. Indirect clues to a person are not found.

## Coding

1. Select words with the mouse, or with `Shift` and the arrow keys.
2. Start typing. Matching codes appear, and Enter applies one or makes a new one.

Other ways: drag a code onto the text, press the number key you gave a code, or press `Ctrl+I` to use the selected words as a code. Codes may overlap.

In a picture or PDF, drag a rectangle. In a recording, drag along the wave.

The coloured stripes in the margin show which codes cover which lines. Click a passage to see its codes, add a comment or a memo, or remove a code. `Ctrl+Z` undoes any step.

## Codebook

Give each code a definition, a rule for when to use it and when not, and examples. Drag codes to order or nest them. The menu of a code merges, splits or recolours it. `Ctrl`+click chooses several codes to merge.

## Memos and cases

**Memos** hold your thoughts and can be linked to a passage, code, case or finding.

**Cases** are the people or places you study. Give them attributes such as age or role. A source's menu can make one case for each speaker in a transcript.

## Quotes

**Quotes** lists coded passages. Combine codes with and, or, not and near, and narrow the list by source, coder or attribute. Click a quote to go to its place in the text.

## Analysis

| Tab | Answers |
|---|---|
| Codes by case | Who talks about what. Click a number to see its quotes |
| Codes together | Which codes meet in the same passages |
| Words, In context | Which words are used, and in which sentences |
| New codes | How many new codes each source added, to help you judge saturation |
| Agreement | How alike two coders worked. See [AGREEMENT.md](AGREEMENT.md) |

**Themes** gathers codes into themes. Drag a code onto a theme to move it.

## Findings

A finding is one sentence you want to claim.

1. Choose **New finding**, write the sentence, and choose the codes it rests on.
2. Weigh each quote: `F` supports it, `A` speaks against it, `S` sets it aside.
3. Look at who is silent. The app names participants with no weighed quote.

Each quote has a trail: who coded it, on which day, and what the code was called then. If the text of a quote changes later, the finding asks you to look at it again.

**Decisions** lists merges, splits, moves and weighings with dates. Add your reasons there.

**Check a manuscript** compares the quotations in your chapter with the sources. It reads Word, PDF, LaTeX and text. A quotation can be exact, changed, not found, given to the wrong person, or joined from separate places. The app does not change your manuscript.

**Evidence pack** saves findings, quotes and decisions as one web page that opens in any browser without a network. You can hide names in it.

## Two coders

1. Export the project for the other person.
2. They open it, choose their own name as coder, and code.
3. They export it. You choose Add a colleague's coding in the project menu.
4. Compare in Analysis, Agreement.

## Suggestions

Off until you turn them on in Settings, Suggestions. Choose Ollama on your computer, Anthropic with your own key, or another service, and read what is sent. Then choose **Suggest** in Read. You accept or reject each suggestion. Read [PRIVACY.md](PRIVACY.md) first if your texts come from real people.

## Reports, export and backups

- **Save as…** in each view writes Word, Excel or CSV. `Ctrl+P` prints a text with its codes.
- **Export for other programs** writes a `.qdpx`. The codebook alone can be saved as `.qdc`.
- **Backups** shows the daily copies and brings one back. The present state is copied first.
- Settings, Your data saves all projects as one archive. Do that before you change computers.
