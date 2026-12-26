---
sidebar_position: 11
title: "Feishu / Lark"
description: "Send messages from Reformed Agent to Feishu (send only for now)"
---

# Feishu / Lark Setup

:::warning Send only for now
Reformed Agent can send messages to Feishu, such as cron results, but does not receive them: the bot never sees or answers a message. It does not support Lark.
:::

This guide assumes that you have already run `reformed setup`. If you use a named profile, edit the files in `~/.reformed-agent/profiles/<name>/` instead, and add `--profile <name>` straight after `reformed` in every command in this guide.

## Step 1: Create a Feishu App

1. Open the [Feishu developer console](https://open.feishu.cn/) and create an app.
2. Turn on the bot for the app.
3. Let the app send messages. To send images and files, also let it upload them.
4. Copy the **App ID** and the **App Secret**.
5. Publish the app, then add the bot to the chat that it should post in.

Anyone with the App Secret can act as the app. Do not share it, and do not commit it to Git.

## Step 2: Configure Reformed Agent

Merge this into any existing `platforms` section in `~/.reformed-agent/config.yaml`:

```yaml
platforms:
  feishu:
    enabled: true
    app_id: "cli_xxx"
    app_secret: ${FEISHU_APP_SECRET}
```

Then put the secret in `~/.reformed-agent/.env`:

```bash
FEISHU_APP_SECRET=your-app-secret
```

The gateway does not read `FEISHU_APP_SECRET` by itself. `config.yaml` takes the value from it through `${FEISHU_APP_SECRET}`.

`reformed gateway setup` can also ask for these values and save them for you.

### Settings

Put these directly under `platforms.feishu`, not under `extra`:

| Setting | Required | Meaning |
|---------|----------|---------|
| `app_id` | Yes | App ID of the Feishu app |
| `app_secret` | Yes | App Secret of the Feishu app |

The adapter always uses `https://open.feishu.cn`. No setting changes the address.

## Step 3: Start the Gateway

```bash
reformed gateway run
```

The gateway asks Feishu for an access token when the adapter starts, so it needs a working connection to Feishu at that point.

## Step 4: Send a Message

Leave the gateway running. In another terminal, create a job that names the ID of the chat:

```bash
reformed cron create --schedule '0 9 * * *' --prompt 'Summarise the latest technology news.' --deliver feishu:oc_xxx
```

This job runs at 9 am UTC each day. If you set `FEISHU_HOME_CHANNEL` in `~/.reformed-agent/.env`, `--deliver feishu` is enough.

Do not test with `reformed cron run`, which prints the result in the terminal and does not send it.

The agent can also send with its `send_message` tool, which is off by default. [Turn it on](/user-guide/messaging/whatsapp-cloud#step-3-let-the-agent-send-messages), then ask from a chat platform that can receive messages.

## How the Adapter Sends

- **Destination:** a Feishu chat ID, which starts with `oc_`. The adapter does not accept a user ID or an email address.
- **Text** is sent as plain text. Markdown symbols appear as written.
- **Files:** images arrive as images, audio as audio and anything else as a file. A caption follows as a separate text message, except for an image sent by link, which goes in 1 post with its caption.

## Troubleshooting

### 'Feishu is enabled but app_id/app_secret is missing; skipping feishu adapter.'

Check that both settings are directly under `platforms.feishu`.

If no other platform starts, the gateway stops with `Gateway startup failed: platforms are enabled but no adapters registered.`
