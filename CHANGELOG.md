# Changelog

What changed in each version of Pista Local AI. Versions follow [semantic versioning](https://semver.org).

## Unreleased

- Runs on macOS 14 and newer, on Macs with an Apple chip and with Intel. It finds the memory and the chip, installs Ollama without a password, and uses Cmd for the shortcuts.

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
