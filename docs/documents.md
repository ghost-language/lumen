# Documents

What people read about a game, such as its design, notes, a story and a list of what is still to do, is kept in `documents` as Markdown.
You write it on the page as it looks.

Press + beside *Documents* in the *Resources* panel to make one. Any other `.md` file opens the same way. Documents aren't part of a
game that you build.

## Write

Click anywhere on the page and type. Return begins a new paragraph, and ⇧Return a new line in the same one. The arrow keys go from
one block to the next.

A block can be something else than text. Type `/` in an empty one and choose from the list, choose from the menu at the left of the
toolbar, or type how it begins in Markdown:

| Type | To begin |
|---|---|
| `#`, `##`, `###` and a space | A heading |
| `-` and a space | A bulleted list |
| `1.` and a space | A numbered list |
| `- [ ]` and a space | A task that can be ticked off |
| `>` and a space | A quote |
| ` ``` ` | A code block |
| `---` | A divider |

Delete at the beginning of a block makes it text again, and then joins it with the one before. In a list, Tab moves an item in and ⇧Tab
out, and Return in an empty item ends the list.

Click ⠿ beside a block to change what it is, duplicate it, move it or delete it.

## Words

| Shortcut | |
|---|---|
| ⌘B | Bold |
| ⌘I | Italic |
| ⇧⌘X | Strikethrough |
| ⌘E | Code |
| ⌘K | Link |
| ⌥⌘1, ⌥⌘2, ⌥⌘3 | Heading, or text again |
| ⌥↑, ⌥↓ | Move the block |
| ⌘D | Duplicate the block |

While the cursor is in words that are bold or a link, you can see the characters that Markdown has around them, and change them. *Link* in the
toolbar is where a link leads: a website, or another file of the game such as `../data/foes.csv`. ⌘-click a link to open it.

## Code, tables and images

A code block has the colors of the language that is in the toolbar, such as `ghost`.

A table, an image and HTML are shown as they look. Click one to edit its Markdown, and click elsewhere to see it again. An image is
written as `![A cat](../sprites/cat.png)`.

## The file

A document is a plain Markdown file, which GitHub and every other editor can show. Only what you change is written, so the rest stays
as you or somebody else wrote it. The buttons beside the tabs, or ⌥⌘P, switch between the page and its *Source*. Use the source to select
text across several blocks. ⌘F finds in it.

The *Outline* panel lists the headings. A document with more than 1,000 blocks opens as a page to read, and you edit its source.
