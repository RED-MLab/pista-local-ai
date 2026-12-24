# Changelog

What changed in each version of Pista Local AI. Versions follow [semantic versioning](https://semver.org).

## v1.0.0

The first public release. Before this, the app was called Local Chat. Chats and settings from it move over on the first start.

### Chat

- Replies appear word by word, with a Stop button and the speed in tokens per second.
- Markdown with lists, tables and code blocks, and a copy button on every code block.
- Model dropdown below the input. The old model leaves the RAM before the new one is loaded.
- Normal, Code and Education modes, and a tone that you pick or write yourself.
- Groups for related chats. Chats can be renamed, moved and deleted.

### Models

- Models page with a list of popular models for chat, code and education.
- Recommendations based on this computer's RAM, with download size and RAM for each quantization.
- Install with a progress bar and a Cancel button, and delete models again.

### App

- Starts Ollama when it is not running, and stops it again on close if the app started it.
- Collapsible sidebar and a chat width of Narrow, Medium, Wide or Full.
- Clear messages for common problems, such as too little RAM or a missing model.
- Entry with an icon in the app menu, with scripts to install and uninstall.
- Chats and settings are saved on this computer as JSON files.
