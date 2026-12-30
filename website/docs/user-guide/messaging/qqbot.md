# QQ Bot

Reformed Agent sends QQ messages through the [Official QQ Bot API (v2)](https://bot.q.qq.com/wiki/develop/api-v2/).

:::warning Sending only
The gateway does not receive QQ messages. You cannot chat with the agent, run a command or approve an action from QQ. To chat, use a platform that can receive messages, such as [Telegram](telegram.md).
:::

## What it can send

- The results of scheduled jobs that deliver to `qqbot`.
- Messages that the agent sends with its `send_message` tool, which is off by default. [Turn it on](whatsapp-cloud.md#step-3-let-the-agent-send-messages).
- Images from your computer or from a web address.
- For any other file, the file name and the caption as text. The file itself is not sent.

## Set up the gateway

Register an app at [q.qq.com](https://q.qq.com) and note:

- the App ID
- the client secret, which the site calls the App Secret

Run the gateway wizard, select QQ Bot and enter the values:

```bash
reformed gateway setup
```

The wizard saves the settings in `config.yaml` in the agent's home folder, which is `~/.reformed-agent` by default. You can also write them yourself:

```yaml
platforms:
  qqbot:
    enabled: true
    app_id: "your app ID"
    client_secret: "your client secret"
    markdown_support: true  # send text as Markdown, the default
```

Keep this file private, because it holds a secret.

Then start the gateway:

```bash
reformed gateway start
```

## Choose who gets scheduled results

Give a scheduled job the delivery target `qqbot:` followed by the user's OpenID. The gateway treats an ID that starts with `group_`, `grp_` or `qqgroup_` as a group. This platform has no home channel variable, so each job must name the user or group.

The gateway reads the App ID and the client secret from `config.yaml` only. The adapter does not transcribe voice messages, because it does not receive them.

## Troubleshooting

| Problem | What to do |
|---------|------------|
| `QQBot is enabled but app_id/client_secret is missing` | Set both values under `platforms.qqbot`, or run `reformed gateway setup`. |
| `QQBot API error` | Read the rest of the message, which comes from QQ. If it refuses Markdown, set `markdown_support: false`. |
