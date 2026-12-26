---
sidebar_position: 14
title: "WeCom (Enterprise WeChat)"
description: "Send messages from Reformed Agent to WeCom (use WeCom Callback to receive them)"
---

# WeCom (Enterprise WeChat)

:::warning Send only for now
Reformed Agent's `wecom` platform can send messages, such as cron results, but does not receive them. To talk to the agent in WeCom, set up [WeCom Callback](./wecom-callback.md) instead.
:::

This guide assumes that you have already run `reformed setup`. If you use a named profile, edit the files in `~/.reformed-agent/profiles/<name>/` instead, and add `--profile <name>` straight after `reformed` in every command in this guide.

## Step 1: Create a WeCom App

In the [WeCom Admin Console](https://work.weixin.qq.com/):

1. Create a self-built app.
2. Copy the **Corp ID** of your organisation.
3. Copy the app's **Agent ID** and **Secret**.
4. Let the app reach the people who should get its messages.

The adapter needs an app. The ID and secret of a WeCom AI Bot do not work.

Anyone with the secret can send as the app. Do not share it, and do not commit it to Git.

## Step 2: Configure Reformed Agent

Merge this into any existing `platforms` section in `~/.reformed-agent/config.yaml`:

```yaml
platforms:
  wecom:
    enabled: true
    corp_id: "your-corp-id"
    agent_id: "1000002"
    secret: ${WECOM_SECRET}
```

Then put the secret in `~/.reformed-agent/.env`:

```bash
WECOM_SECRET=your-app-secret
```

The gateway does not read `WECOM_SECRET` by itself. `config.yaml` takes the value from it through `${WECOM_SECRET}`.

All 3 settings are required. Put them directly under `platforms.wecom`, not under `extra`, and keep the quotation marks around the Agent ID. `reformed gateway setup` can also ask for them and save them for you.

## Step 3: Start the Gateway

```bash
reformed gateway run
```

## Step 4: Send a Message

Leave the gateway running. In another terminal, create a job that names the WeCom user ID:

```bash
reformed cron create --schedule '0 9 * * *' --prompt 'Summarise the latest technology news.' --deliver wecom:zhangsan
```

This job runs at 9 am UTC each day. If you set `WECOM_HOME_CHANNEL` in `~/.reformed-agent/.env`, `--deliver wecom` is enough.

Do not test with `reformed cron run`, which prints the result in the terminal and does not send it.

The agent can also send with its `send_message` tool, which is off by default. [Turn it on](/user-guide/messaging/whatsapp-cloud#step-3-let-the-agent-send-messages), then ask from a chat platform that can receive messages.

## How the Adapter Sends

- **Destination:** a WeCom user ID or a group chat ID. An ID of 8 or more characters that starts with `wr`, `ww` or `wm` is treated as a group chat, and any other ID as a user.
- **Access token:** the gateway asks WeCom for a token once and keeps it until it stops. If messages no longer arrive, restart the gateway.

## Troubleshooting

### 'WeCom is enabled but corp_id/agent_id/secret is missing; skipping wecom adapter.'

Check that all 3 settings are directly under `platforms.wecom`. An Agent ID without quotation marks counts as missing.

If no other platform starts, the gateway stops with `Gateway startup failed: platforms are enabled but no adapters registered.`
