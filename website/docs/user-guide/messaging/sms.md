---
sidebar_position: 8
sidebar_label: "SMS (Twilio)"
title: "SMS (Twilio)"
description: "Send SMS messages from Reformed Agent through Twilio (send only for now)"
---

# SMS Setup (Twilio)

:::warning Send only for now
Reformed Agent can send SMS messages, such as cron results, but does not receive them: the agent never sees or answers a text.
:::

This guide assumes that you have already run `reformed setup`. If you use a named profile, edit the files in `~/.reformed-agent/profiles/<name>/` instead, and add `--profile <name>` straight after `reformed` in every command in this guide.

## Prerequisites

- **Twilio account:** [sign up at twilio.com](https://www.twilio.com/try-twilio)
- **A Twilio phone number** that can send SMS

You do not need to set a webhook in Twilio, because the gateway receives nothing from it.

## Step 1: Get Your Twilio Credentials

1. Go to the [Twilio Console](https://console.twilio.com/).
2. Copy your **Account SID** and **Auth Token** from the dashboard.
3. Go to **Phone Numbers → Manage → Active Numbers** and note your phone number in E.164 format, such as `+15551234567`.

## Step 2: Configure Reformed Agent

Merge this into any existing `platforms` section in `~/.reformed-agent/config.yaml`:

```yaml
platforms:
  sms:
    enabled: true
    account_sid: ${TWILIO_ACCOUNT_SID}
    auth_token: ${TWILIO_AUTH_TOKEN}
    from_number: ${TWILIO_PHONE_NUMBER}
```

Then put the 3 values in `~/.reformed-agent/.env`:

```bash
TWILIO_ACCOUNT_SID=ACxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
TWILIO_AUTH_TOKEN=your_auth_token_here
TWILIO_PHONE_NUMBER=+15551234567
```

The optional [telephony skill](/reference/skills-catalog) reads the same 3 variables. The gateway does not read them by itself, so the `config.yaml` block is needed even if the skill already works.

### Settings

Put these directly under `platforms.sms`, not under `extra`:

| Setting | Required | Meaning |
|---------|----------|---------|
| `account_sid` | Yes | Twilio Account SID |
| `auth_token` | Yes | Twilio Auth Token |
| `from_number` | Yes | The Twilio number that sends, in E.164 format |
| `provider` | No | `twilio`, which is the default |

## Step 3: Start the Gateway

```bash
reformed gateway run
```

## Step 4: Send a Message

Leave the gateway running. In another terminal, create a job that names the phone number:

```bash
reformed cron create --schedule '0 9 * * *' --prompt 'Summarise the latest technology news.' --deliver sms:+15559876543
```

This job runs at 9 am UTC each day. If you set `SMS_HOME_CHANNEL` in `~/.reformed-agent/.env`, `--deliver sms` is enough.

Do not test with `reformed cron run`, which prints the result in the terminal and does not send it.

The agent can also send with its `send_message` tool, which is off by default. [Turn it on](/user-guide/messaging/whatsapp-cloud#step-3-let-the-agent-send-messages), then ask from a chat platform that can receive messages.

## How the Adapter Sends

- **Destination:** a phone number in E.164 format.
- **Cost:** Twilio charges for the messages that it sends.
- **Long messages** are passed to Twilio whole. The adapter does not split them, so Twilio can reject a very long result.
- **Media:** a file with an HTTP or HTTPS link is sent as MMS. A file on the gateway's computer is not sent: the message names it instead.

## Troubleshooting

### The adapter is skipped

The gateway prints the reason at startup. Check that `account_sid`, `auth_token` and `from_number` are all set.

If no other platform starts, the gateway stops with `Gateway startup failed: platforms are enabled but no adapters registered.`

### Messages fail to send

Check the Account SID, the Auth Token and the sending number, and look for the message in the Twilio Console logs.
