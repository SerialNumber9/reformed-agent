---
sidebar_position: 8
title: "Mattermost"
description: "Send messages from Reformed Agent to Mattermost (send only for now)"
---

# Mattermost Setup

:::warning Send only for now
Reformed Agent can send messages to Mattermost, such as cron results, but does not receive them: the bot never sees or answers a message.
:::

This guide assumes that you have already run `reformed setup`. If you use a named profile, edit the files in `~/.reformed-agent/profiles/<name>/` instead, and add `--profile <name>` straight after `reformed` in every command in this guide.

## Step 1: Enable Bot Accounts

Bot accounts must be enabled on your Mattermost server before you can create one.

1. Log in to Mattermost as a **System Admin**.
2. Go to **System Console** → **Integrations** → **Bot Accounts**.
3. Set **Enable Bot Account Creation** to **true**.
4. Click **Save**.

If you do not have System Admin access, ask your Mattermost administrator to enable bot accounts and create one for you.

## Step 2: Create a Bot Account

1. In Mattermost, click the **☰** menu (top left) → **Integrations** → **Bot Accounts**.
2. Click **Add Bot Account**.
3. Choose a username, such as `reformed`. The `Member` role is enough.
4. Click **Create Bot Account**.
5. Copy the **bot token** straight away.

:::warning[Token shown only once]
Mattermost shows the bot token only when you create the account. If you lose it, create a new one in the bot account settings. Anyone with the token controls the bot, so do not share it or commit it to Git.
:::

You can also use a **personal access token**, which makes the agent post as your own user.

## Step 3: Add the Bot to Channels

1. Open the channel that the bot should post in.
2. Click the channel name → **Add Members**.
3. Search for the bot's username and add it.

To get the **Channel ID**, click the channel name → **View Info**. You need it in step 6.

## Step 4: Configure Reformed Agent

Add these lines to `~/.reformed-agent/.env`:

```bash
MATTERMOST_SERVER_URL=https://mm.example.com
MATTERMOST_TOKEN=your-bot-token
```

Both are required. `MATTERMOST_TOKEN` also turns the platform on. `reformed gateway setup` can ask for the same values and save them in `config.yaml`.

### Replies in Threads

To let a message that names a thread arrive in that thread, set the reply mode in `config.yaml`:

```yaml
platforms:
  mattermost:
    reply_to_mode: thread
```

The default is `off`, which posts flat messages in the channel. Put the setting directly under `platforms.mattermost`, not under `extra`.

## Step 5: Start the Gateway

```bash
reformed gateway run
```

## Step 6: Send a Message

Leave the gateway running. In another terminal, create a job that names the Channel ID:

```bash
reformed cron create --schedule '0 9 * * *' --prompt 'Summarise the latest technology news.' --deliver mattermost:abc123def456ghi789jkl012mn
```

This job runs at 9 am UTC each day. If you set `MATTERMOST_HOME_CHANNEL` in `~/.reformed-agent/.env`, `--deliver mattermost` is enough.

Do not test with `reformed cron run`, which prints the result in the terminal and does not send it.

The agent can also send with its `send_message` tool, which is off by default. [Turn it on](/user-guide/messaging/whatsapp-cloud#step-3-let-the-agent-send-messages), then ask from a chat platform that can receive messages.

## Troubleshooting

### 'Mattermost is enabled but server_url/token is missing; skipping mattermost adapter.'

Check the spelling of both variables, and that they are in the `.env` file of the profile that you started.

If no other platform starts, the gateway stops with `Gateway startup failed: platforms are enabled but no adapters registered.`

### Messages fail to send

Check that the bot account is active and is a member of the channel. Then check the token and the server URL:

```bash
curl -H "Authorization: Bearer YOUR_TOKEN" \
  https://your-server/api/v4/users/me
```

If this returns your bot's details, the token is valid. If it returns an error, create a new token.
