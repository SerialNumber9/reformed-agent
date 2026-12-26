# BlueBubbles (iMessage)

:::warning Send only for now
Reformed Agent can send messages through BlueBubbles, such as cron results, but does not receive them: the agent never sees or answers a message.
:::

[BlueBubbles](https://bluebubbles.app/) is a free, open-source macOS server that connects iMessage to other devices. This guide assumes that you have already run `reformed setup`. If you use a named profile, edit the files in `~/.reformed-agent/profiles/<name>/` instead, and add `--profile <name>` straight after `reformed` in every command in this guide.

## Prerequisites

- A **Mac** that is always on and runs [BlueBubbles Server](https://bluebubbles.app/)
- An Apple ID signed in to Messages on that Mac
- The BlueBubbles [Private API helper](https://docs.bluebubbles.app/helper-bundle/installation), because the adapter sends every text through the Private API
- A network connection from the gateway to the BlueBubbles server

## Step 1: Get the Server URL and Password

In BlueBubbles Server, open **Settings → API** and note the server URL, such as `http://192.168.1.10:1234`, and the server password.

## Step 2: Configure Reformed Agent

Merge this into any existing `platforms` section in `~/.reformed-agent/config.yaml`:

```yaml
platforms:
  bluebubbles:
    enabled: true
    server_url: "http://192.168.1.10:1234"
    password: ${BLUEBUBBLES_PASSWORD}
```

Then put the password in `~/.reformed-agent/.env`:

```bash
BLUEBUBBLES_PASSWORD=your-server-password
```

The gateway does not read `BLUEBUBBLES_PASSWORD` by itself. `config.yaml` takes the value from it through `${BLUEBUBBLES_PASSWORD}`.

Both settings are required. Put them directly under `platforms.bluebubbles`, not under `extra`. `reformed gateway setup` can also ask for them and save them for you.

## Step 3: Start the Gateway

```bash
reformed gateway run
```

## Step 4: Send a Message

Leave the gateway running. In another terminal, create a job that names the chat GUID:

```bash
reformed cron create --schedule '0 9 * * *' --prompt 'Summarise the latest technology news.' --deliver 'bluebubbles:<chat-guid>'
```

This job runs at 9 am UTC each day. If you set `BLUEBUBBLES_HOME_CHANNEL` in `~/.reformed-agent/.env`, `--deliver bluebubbles` is enough.

Do not test with `reformed cron run`, which prints the result in the terminal and does not send it.

Keep the quotation marks, because a chat GUID can contain `;`.

The agent can also send with its `send_message` tool, which is off by default. [Turn it on](/user-guide/messaging/whatsapp-cloud#step-3-let-the-agent-send-messages), then ask from a chat platform that can receive messages.

## How the Adapter Sends

- **Destination:** the GUID that BlueBubbles gives an existing chat. The adapter does not look up a chat by phone number or email address, and does not create one.
- **Files** are sent as attachments.
- **Edits:** the adapter cannot change a message that it has sent.

## Troubleshooting

### The adapter is skipped

The gateway prints the reason at startup. Check that `server_url` and `password` are both set.

If no other platform starts, the gateway stops with `Gateway startup failed: platforms are enabled but no adapters registered.`

### Messages fail to send

- Check that the Mac is on, that BlueBubbles Server is running and that the gateway can reach the server URL.
- Check that the Private API helper is installed and connected.
- Check that the destination is a chat GUID, not a phone number.
