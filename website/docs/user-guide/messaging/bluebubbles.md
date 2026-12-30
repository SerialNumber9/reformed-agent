# BlueBubbles (iMessage)

Reformed Agent sends iMessages through [BlueBubbles](https://bluebubbles.app/), a free, open source server that runs on a Mac.

:::warning Sending only
The gateway does not receive iMessage messages. You cannot chat with the agent, run a command or approve an action from iMessage. To chat, use a platform that can receive messages, such as [Telegram](telegram.md).
:::

## What it can send

- The results of scheduled jobs that deliver to `bluebubbles`.
- Messages that the agent sends with its `send_message` tool, which is off by default. [Turn it on](whatsapp-cloud.md#step-3-let-the-agent-send-messages).
- Files and images from your computer, as attachments. A caption follows as a separate message.
- Images with a web address, which the gateway downloads first. If the download fails, the address goes out as text.

## Set up the gateway

You need a Mac that stays on, with Messages signed in and [BlueBubbles Server](https://bluebubbles.app/) running. In BlueBubbles Server, open **Settings → API** and note:

- the server URL, such as `http://192.168.1.10:1234`
- the server password

The computer that runs the gateway must be able to reach that URL.

Run the gateway wizard, select BlueBubbles (iMessage) and enter the values:

```bash
reformed gateway setup
```

The wizard saves the settings in `config.yaml` in the agent's home folder, which is `~/.reformed-agent` by default. You can also write them yourself:

```yaml
platforms:
  bluebubbles:
    enabled: true
    server_url: "http://192.168.1.10:1234"
    password: "your server password"
```

Keep this file private, because it holds a secret.

Then start the gateway:

```bash
reformed gateway start
```

## Choose who gets scheduled results

Give a scheduled job the delivery target `bluebubbles:` followed by the chat's GUID, such as `bluebubbles:iMessage;-;+15551234567`. To use plain `bluebubbles` as the target, set the GUID in the environment variable `BLUEBUBBLES_HOME_CHANNEL`.

The gateway reads the server URL and the password from `config.yaml` only. You do not need to register a webhook in BlueBubbles Server.

The adapter sends text through the BlueBubbles Private API, so install its [helper](https://docs.bluebubbles.app/helper-bundle/installation) on the Mac first.

It does not send reactions, typing indicators or read receipts, and it cannot edit a message. It needs the chat's GUID. It does not look up a phone number or an email address.

## Troubleshooting

| Problem | What to do |
|---------|------------|
| `BlueBubbles is enabled but server_url/password is missing` | Set both values under `platforms.bluebubbles`, or run `reformed gateway setup`. |
| `BlueBubbles send failed` | Check that the Mac is on, the server is running and the gateway's computer can open the server URL. |
| `BlueBubbles API error` | Read the rest of the message, which comes from the server. The password or the GUID may be wrong. |
