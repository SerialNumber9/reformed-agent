---
sidebar_position: 14
title: "WeCom (Enterprise WeChat)"
description: "Send scheduled job results from Reformed Agent to WeCom"
---

# WeCom (Enterprise WeChat)

Reformed Agent sends messages to [WeCom](https://work.weixin.qq.com/) (企业微信) through the API for self-built apps. To chat with the agent from WeCom, use [WeCom Callback](wecom-callback.md) instead.

:::warning Sending only
The gateway does not receive WeCom messages. You cannot chat with the agent, run a command or approve an action from WeCom. To chat, use a platform that can receive messages, such as [Telegram](telegram.md).
:::

## What it can send

- The results of scheduled jobs that deliver to `wecom`.
- Messages that the agent sends with its `send_message` tool, which is off by default. [Turn it on](whatsapp-cloud.md#step-3-let-the-agent-send-messages).
- Files and images from your computer, which the gateway uploads to WeCom first.
- Images with a web address, which the gateway downloads first. If the download fails, the address goes out as text.

## Set up the gateway

In the [WeCom admin console](https://work.weixin.qq.com/), create a self-built app and note:

- the Corp ID
- the app's Agent ID
- the app's secret

Run the gateway wizard, select WeCom (Enterprise WeChat) and enter the values:

```bash
reformed gateway setup
```

The wizard saves the settings in `config.yaml` in the agent's home folder, which is `~/.reformed-agent` by default. You can also write them yourself:

```yaml
platforms:
  wecom:
    enabled: true
    corp_id: "your corp ID"
    agent_id: "1000002"
    secret: "your app secret"
```

Keep this file private, because it holds a secret.

Then start the gateway:

```bash
reformed gateway start
```

## Choose who gets scheduled results

Give a scheduled job the delivery target `wecom:` followed by a user ID or a group chat ID. The gateway treats an ID of 8 or more characters that starts with `wr`, `ww` or `wm` as a group. To use plain `wecom` as the target, set the user ID or chat ID in the environment variable `WECOM_HOME_CHANNEL`.

The gateway reads these 3 settings from `config.yaml` only. It does not use WeCom's AI Bot connection, so a bot ID has no effect.

## Troubleshooting

| Problem | What to do |
|---------|------------|
| `WeCom is enabled but corp_id/agent_id/secret is missing` | Set all 3 values under `platforms.wecom`, or run `reformed gateway setup`. |
| `WeCom API error` | Read the rest of the message, which comes from WeCom. |
