# QQ Bot

:::warning Send only for now
Reformed Agent can send messages to QQ, but does not receive them: the bot never sees or answers a message. Scheduled jobs cannot deliver to QQ either.
:::

The adapter sends through the [Official QQ Bot API](https://bot.q.qq.com/wiki/develop/api-v2/). This guide assumes that you have already run `reformed setup`. If you use a named profile, edit the files in `~/.reformed-agent/profiles/<name>/` instead, and add `--profile <name>` straight after `reformed` in every command in this guide.

## Step 1: Create a QQ Bot

1. Register an application at [q.qq.com](https://q.qq.com).
2. Copy its **App ID** and **App Secret**.

Anyone with the App Secret can act as the bot. Do not share it, and do not commit it to Git.

## Step 2: Configure Reformed Agent

Merge this into any existing `platforms` section in `~/.reformed-agent/config.yaml`:

```yaml
platforms:
  qqbot:
    enabled: true
    app_id: "your-app-id"
    client_secret: ${QQ_CLIENT_SECRET}
```

Then put the App Secret in `~/.reformed-agent/.env`:

```bash
QQ_CLIENT_SECRET=your-app-secret
```

`reformed gateway setup` can also ask for these values and save them for you.

### Settings

Put these directly under `platforms.qqbot`, not under `extra`:

| Setting | Required | Meaning |
|---------|----------|---------|
| `app_id` | Yes | App ID of the bot. Keep the quotation marks. |
| `client_secret` | Yes | App Secret of the bot |
| `markdown_support` | No | Send text as Markdown. The default is `true`. |

## Step 3: Start the Gateway

```bash
reformed gateway run
```

## Step 4: Send a Message

The agent can also send with its `send_message` tool, which is off by default. [Turn it on](/user-guide/messaging/whatsapp-cloud#step-3-let-the-agent-send-messages), then ask from a chat platform that can receive messages.

`reformed cron create` has no QQ destination.

## How the Adapter Sends

- **Images** are uploaded to QQ.
- **Other files** are not sent: the message names the file instead.

## Troubleshooting

### The adapter is skipped

The gateway prints the reason at startup. Check that `app_id` and `client_secret` are both set.

If no other platform starts, the gateway stops with `Gateway startup failed: platforms are enabled but no adapters registered.`
