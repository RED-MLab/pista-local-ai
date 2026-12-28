# What is local AI?

A **model** is a file that has learned from a lot of text and can write answers. Services like ChatGPT run their models on computers far away. **Local AI** runs the model on your own computer.

- **Private.** Your messages, documents and pictures stay on this computer.
- **Free.** There is no subscription, no account and no limit.
- **Works offline.** You only need the internet to download a model once.

The price for this is speed. A laptop is much smaller than a data centre, so local models know less and write more slowly than the biggest online ones. For writing, learning, coding help, summaries and ideas they are very useful.

This app is the window you type in. **Ollama** is the free program in the background that runs the models.

# First steps

1. **Ollama.** If it is missing, the app shows an *Install Ollama* button. Click it and wait a few minutes.
2. **A model.** Open **Models** on the left. The page looks at your computer and shows *Best for this computer*. Click *Install*.
3. **A question.** Click **New chat**, write what you want to know and press Enter. The first answer takes longer, because the model has to be loaded into the memory.

You can keep several models and switch between them with the menu below the input.

# Choose a model

**The size.** 3B means three billion connections. Bigger models know more and make fewer mistakes, but need more memory and are slower.

- 8 GB of RAM: models up to 4B
- 16 GB of RAM: models up to 9B
- 32 GB of RAM or a graphics card with 12 GB: models up to 14B
- 64 GB of RAM or a graphics card with 24 GB: models around 30B

**The labels.** *Fast* fits into your graphics card. *Runs well* fits into your RAM. *Slow* works, but needs patience. *Tight* leaves little for other apps. *Too big* will not work.

**The version.** q4, q5 and q8 say how much a model was compressed. **q4_K_M** is the best choice for most people. q8 is a little more exact and twice as big.

**The kind.** *Chat* models are good at everything. *Code* models know programming best. *Education* models reason step by step. *Pictures* models can see.

If the numbers for your computer are wrong, click *Not right?* on the Models page and type in your RAM and graphics memory.

# Write good messages

Models can't guess what you have in mind. A good message says:

- **What you want:** "Write an email", "Explain", "Make a list of five".
- **For whom:** "for my landlord", "for a ten-year-old".
- **How:** "short", "friendly", "as a table".

Compare "Write about dogs" with "Write three short, funny sentences about dogs for a birthday card".

**Not happy with the answer?** Say what should change: "Shorter, please." You can also change your own message with the pencil, or click the round arrow below the answer to get another one.

**Check important facts.** All models sometimes invent things and sound very sure about it. Don't rely on them for health, law or money.

**Start a new chat for a new topic.** Short chats are faster and the model doesn't mix things up.

# Modes and tones

**Modes** change what the model does. You can switch at any time below the input.

- **Normal** is a helper for everything.
- **Code** gives complete code with short explanations.
- **Education** is a tutor that explains step by step and asks you questions.

**Tones** change how it sounds, such as friendly, formal or concise. Pick one before the first message, because a chat keeps its tone. You can write your own in the settings, for example "calm and a little funny".

# Projects

A project keeps chats about one topic together. Click the folder with the plus on the left to make one. Every project can have:

- **Instructions** that all its chats follow, such as "I study biology in the second year. Use simple English."
- **Documents** that all its chats can read, such as your lecture notes.

New chats that you start on the project's page belong to it. To move an old chat, point at it in the list, click the three dots and pick a project.

# Documents

Click the paper clip or press **Ctrl + O** to add files to a message. In many windows you can also drop them on the app. Every model can read them:

- PDF, Word (DOCX), LibreOffice (ODT) and PowerPoint (PPTX)
- Text, Markdown, CSV tables, web pages and program code

For Excel tables, save them as CSV first. A PDF that is only a scan has no text in it. Take a picture of the page instead and use a model that can see.

**Long documents.** A model can only keep a few pages in mind. If a document is longer, the app picks the parts that fit your question best and tells you below the answer how much was read. Ask about one thing at a time and use words from the document. With enough RAM, you can raise the *Memory of the model* in the settings.

# Pictures

Some models can see. They describe photos, read text in screenshots, explain charts or help with homework on paper. Models that can do this have a small picture icon on the Models page.

Add a picture with the paper clip and ask about it. If your model can't see, the app tells you which one to use.

Models can only look at pictures here. They can't draw them.

# Thinking models

Some models can **think** before they answer. They have a small brain icon. Turn it on with the *Think* button below the input.

Thinking helps with maths, logic and hard questions, but it can take minutes on a laptop. For simple questions, leave it off. Below the answer you can open what the model thought.

# Make it yours

Open the settings with the gear next to your name, and click **Look**. Every click shows the result at once. *Save* keeps it, and *Cancel* brings the old look back.

- **Theme:** ten sets of colours. Eight are dark. *Cream* and *Snow* are light, which is easier to read in a sunny room.
- **Colour of the outlines:** the thin lines around what matters.
- **Background:** plain, a quiet pattern, or your own picture.
- **Size of everything:** bigger text for tired eyes, or smaller to see more.

**Four looks to try**

- **Night sky:** *Midnight* with *Stars*
- **Coffee break:** *Coffee* with *Glow* and yellow outlines
- **Hacker:** *Terminal* with *Grid*
- **Pista garden:** *Cream* with *Pistachios* and green outlines

**Your own picture.** Calm pictures work best, such as a sky, a forest or a wall. If the text is hard to read, let the theme cover more of it, for example 80%.

**Your photo and your name.** They are under *You* in the settings. The photo is shown next to your messages. The model can't see it.

**About you.** Write what every answer should keep in mind: "I'm a nurse. I speak Urdu and English. Keep it short." Two or three sentences are best, because the model reads them each time.

**Symbols for projects.** Point at a project in the list, click the three dots and pick *Change symbol*. There are 70, or use a picture, such as a logo.

# Pista and the worker

**The pista in the corner** is a helper. Let the mouse rest on something, and it explains what that is for. When nothing happens for a while, it has a tip. Click it to hear more. It is quiet while an answer is written.

- The small loudspeaker in its bubble turns the voice off and on.
- *Hide Pista* sends it away. It comes back in the settings, under *Pista*.

What it says is written into the app. It is not an AI, it doesn't listen, and it doesn't know what you write.

**The worker next to the send button** shows in its small think bubble what the model is doing:

- A bar that fills up: the model is loaded into the memory
- Lines of text: it reads your message or your documents
- An eye: it looks at your picture
- Three dots: it thinks. Maths signs, code, a list, a question mark or a light bulb show what it is thinking about.
- A pen: it writes the answer
- A check mark: it is done

Under *Pista* in the settings, you can choose another worker: a robot, a professor, an alien, a space suit, a brain or a simple symbol. *No worker* sends it home.

# If something doesn't work

**The answers are slow.** Pick a smaller model, close other apps, start a new chat, and turn off *Think*. A laptop is also faster when it is plugged in.

**Not enough memory.** Close the browser, or pick a model with the label *Runs well*. A smaller *Memory of the model* in the settings helps too.

**The model talks nonsense.** Start a new chat, set *Creativity* to *Precise*, or use a bigger model. Very small models are easily confused.

**The model forgot the beginning.** In long chats, the oldest messages fall out of its memory. Raise the *Memory of the model*, or start a new chat with a short summary.

**It doesn't know the news.** A model only knows what it learned before it was made, and it can't look into the internet.

**The pista has no voice.** Look at *Voice* in the settings under *Pista*, and at the volume of the computer. On Linux, one of PipeWire, PulseAudio or ALSA must be installed.

**Ollama doesn't start.** Restart the computer and open the app again. If that doesn't help, install Ollama again from [ollama.com](https://ollama.com/download).

# Your data

Chats, projects and files are only on this computer, in this folder:

`{folder}`

Copy the folder to make a backup. Deleting a chat also deletes its files. The app itself never connects to the internet. Only Ollama does, when you install it or download a model.

To take a chat with you, point at it in the list, click the three dots and pick *Save as file*.

# Words explained

- **Model:** the file that writes the answers.
- **Token:** a piece of a word. 100 tokens are about 75 English words.
- **Tokens per second:** how fast a model writes. 5 is about reading speed.
- **Context, or memory of the model:** how much text it can keep in mind, including your documents.
- **Parameters, like 4B:** the size of a model, in billions.
- **Quantization, like q4:** how much a model was compressed.
- **RAM:** the memory of your computer. The model must fit in it.
- **VRAM:** the memory of a graphics card. Models are fastest there.
- **Prompt:** your message.

# Shortcuts

- **Enter:** send
- **Shift + Enter:** new line
- **Ctrl + N:** new chat
- **Ctrl + K:** search your chats
- **Ctrl + O:** add files
- **Ctrl + B:** show or hide the sidebar
- **Ctrl + comma:** settings
- **F1:** this guide
- **Esc:** close or cancel
