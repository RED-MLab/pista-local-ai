# Changelog

What changed in each version of Pista Local AI. Versions follow [semantic versioning](https://semver.org).

## v0.20.0

### Two little helpers

- A small worker next to the send button shows in its think bubble what the model is doing: loading, reading, looking at a picture, thinking and writing. The bubble follows the thoughts: numbers, code, a plan, doubts or an idea. There are six workers to choose from.
- A pista in the corner explains whatever the mouse is on, gives tips about models, and recommends one for this computer. It talks with its own voice. It can be muted, or sent away.

### Your own look

- 10 themes, two of them light, and 10 colours for the outlines.
- Backgrounds: pistachios, stars, a glow, waves, dots, a grid, or your own picture.
- A photo of you, and 70 symbols or your own pictures for projects.
- Bigger or smaller text and buttons.
- *About you*: a few sentences that every answer keeps in mind.
- The settings have tabs, and the guide has a chapter about all of this.

### macOS

- Runs on macOS 14 and newer, on Macs with an Apple chip and with Intel. It finds the memory and the chip, installs Ollama without a password, and uses Cmd for the shortcuts. Thanks to [@hwbates](https://github.com/hwbates)!

### Better

- The fonts that come with the app are really used now, so that text and icons look the same on every computer. Thanks to [@hwbates](https://github.com/hwbates) again!
- Pictures scroll and move faster.
- In a narrow window, all menus below the message box stay readable.

## v0.19.47

The first public release, for Windows and Linux. Before this, the app was called Local Chat. Chats and settings from it move over on the first start.

### Chat

- Replies appear word by word, with a Stop button and the speed in tokens per second.
- Markdown with lists, tables and code blocks, and a copy button on every code block.
- Documents for every model: PDF, Word, LibreOffice, PowerPoint, text and code. For long ones, the app picks the parts that fit the question.
- Pictures for models that can see.
- Models that can reason may think first, and their thoughts can be read.
- Change a message, or get another answer.
- Normal, Code and Education modes, and a tone that you pick or write yourself.
- Projects with their own instructions and documents.
- Search all chats, pin them, copy them, or save them as Markdown files.

### Models

- Recommendations for this computer, based on its RAM and graphics memory. Both can also be typed in.
- More than 120 downloads for chat, code, education and pictures, with search. Any other model can be installed by its name.
- Install with a progress bar and a Cancel button, and delete models again.

### App

- Installs and updates Ollama with its official installer.
- Starts Ollama when it is not running, and stops it again on close if the app started it.
- A guide, info boxes and first steps for people who are new to local AI.
- Settings for creativity, the memory of the model, and the layout.
- An installer and a portable version for Windows, and an install script for Linux.
- Everything is saved on this computer only.
