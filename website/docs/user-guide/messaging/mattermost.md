---
sidebar_position: 8
title: "Mattermost"
description: "Send scheduled job results from Reformed Agent to Mattermost"
---

# Mattermost Setup

Reformed Agent posts to a Mattermost server as a bot, through the server's REST API (v4).

:::warning Sending only
The gateway does not receive Mattermost messages. You cannot chat with the agent, run a command or approve an action from Mattermost. To chat, use a platform that can receive messages, such as [Telegram](telegram.md).
:::

## What it can send

- The results of scheduled jobs that deliver to `mattermost`.
- Messages that the agent sends with its `send_message` tool, which is off by default. [Turn it on](whatsapp-cloud.md#step-3-let-the-agent-send-messages).
- Files and images from your computer, as attachments.
- Images with a web address, which the gateway downloads first. If the download fails, the address goes out as text.

## Set up the gateway

1. As a Mattermost system admin, open **System Console → Integrations → Bot Accounts** and turn on **Enable Bot Account Creation**.
2. Open **Integrations → Bot Accounts** from the main menu and select **Add Bot Account**. The `Member` role is enough.
3. Copy the token. Mattermost shows it only once.
4. Add the bot to each channel that it should post in, with **Add Members** in the channel's menu.
5. Open **View Info** in the channel's menu and copy the channel ID.

Run the gateway wizard, select Mattermost and enter the values:

```bash
reformed gateway setup
```

The wizard saves the settings in `config.yaml` in the agent's home folder, which is `~/.reformed-agent` by default. You can also write them yourself:

```yaml
platforms:
  mattermost:
    enabled: true
    token: "your bot token"
    server_url: "https://mm.example.com"
```

Keep this file private, because it holds a secret.

Then start the gateway:

```bash
reformed gateway start
```

## Choose who gets scheduled results

Give a scheduled job the delivery target `mattermost:` followed by the channel ID. To use plain `mattermost` as the target, set the channel ID in the environment variable `MATTERMOST_HOME_CHANNEL`.

### Use environment variables

You can put these in the `.env` file in the agent's home folder instead. The token also turns the platform on, unless `config.yaml` has `enabled: false`:

```bash
MATTERMOST_SERVER_URL=https://mm.example.com
MATTERMOST_TOKEN=your-bot-token
MATTERMOST_HOME_CHANNEL=your-channel-id
```

`MATTERMOST_TEAM_ID` is optional.

## Troubleshooting

| Problem | What to do |
|---------|------------|
| `Mattermost is enabled but server_url/token is missing` | Set both values, or run `reformed gateway setup`. |
| Mattermost replies 401 | The token is wrong or was revoked. Create a new one for the bot. |
| Mattermost replies 403 | Add the bot to the channel. |
