---
sidebar_position: 11
title: "Feishu / Lark"
description: "Send scheduled job results from Reformed Agent to Feishu"
---

# Feishu / Lark Setup

Reformed Agent sends messages to Feishu as a bot. It always uses the Feishu address `open.feishu.cn`. No setting changes it to the Lark address, so an app from the Lark console does not work.

:::warning Sending only
The gateway does not receive Feishu messages. You cannot chat with the agent, run a command or approve an action from Feishu. To chat, use a platform that can receive messages, such as [Telegram](telegram.md).
:::

## What it can send

- The results of scheduled jobs that deliver to `feishu`.
- Messages that the agent sends with its `send_message` tool, which is off by default. [Turn it on](whatsapp-cloud.md#step-3-let-the-agent-send-messages).
- Images, audio and other files from your computer. The gateway uploads them to Feishu first.

## Set up the gateway

In the [Feishu developer console](https://open.feishu.cn/):

1. Create an app and turn on its **Bot** capability.
2. Give it permission to send messages as the bot and to upload images and files.
3. Publish the app, then add the bot to the group that it should post in.
4. Copy the **App ID** and the **App Secret**.

You do not need event subscriptions, a callback URL or interactive cards. The wizard also asks for a verification token and an encrypt key. Leave both empty.

Run the gateway wizard, select Feishu / Lark and enter the values:

```bash
reformed gateway setup
```

The wizard saves the settings in `config.yaml` in the agent's home folder, which is `~/.reformed-agent` by default. You can also write them yourself:

```yaml
platforms:
  feishu:
    enabled: true
    app_id: "cli_xxx"
    app_secret: "your app secret"
```

Keep this file private, because it holds a secret.

Then start the gateway:

```bash
reformed gateway start
```

## Choose who gets scheduled results

Give a scheduled job the delivery target `feishu:oc_xxx`, where `oc_xxx` is the chat ID. To use plain `feishu` as the target, set the chat ID in the environment variable `FEISHU_HOME_CHANNEL`.

The gateway reads the App ID and the App Secret from `config.yaml` only. It checks them with Feishu when it starts.

## Troubleshooting

| Problem | What to do |
|---------|------------|
| `Feishu is enabled but app_id/app_secret is missing` | Set both values under `platforms.feishu`, or run `reformed gateway setup`. |
| The adapter does not start | Feishu refused the App ID or the App Secret, or the gateway cannot reach `open.feishu.cn`. |
| A message does not arrive | Check that the bot is in the group and that the published version of the app may send messages. |
