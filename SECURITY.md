# Security

## Report a problem

Please don't open a public issue for a security problem. Open the [Security page](https://github.com/RED-MLab/pista-local-ai/security) of this repository and click **Report a vulnerability**. Only the maintainers can read it.

Please say which version and system you use, and how to repeat the problem. Only the newest version gets fixes.

## What the app does

- It talks to Ollama on your own computer (`127.0.0.1:11434`). It sends no chats, files or usage data to anyone else.
- Installing or updating Ollama runs the official installer from ollama.com, and only after you click the button. On a Mac, the app downloads Ollama from ollama.com itself and checks its signature. On Linux it asks for your password in a window of the system. The app never sees the password.
- Chats and copies of added files are saved unencrypted in your user folder. People who can read your files can read them too.
