---
sidebar_position: 8
sidebar_label: "SMS (Twilio)"
title: "SMS (Twilio)"
description: "Send scheduled job results from Reformed Agent as text messages"
---

# SMS Setup (Twilio)

Reformed Agent sends text messages through [Twilio](https://www.twilio.com/).

:::warning Sending only
The gateway does not receive SMS messages. You cannot chat with the agent, run a command or approve an action from SMS. To chat, use a platform that can receive messages, such as [Telegram](telegram.md).
:::

## What it can send

- The results of scheduled jobs that deliver to `sms`.
- Messages that the agent sends with its `send_message` tool, which is off by default. [Turn it on](whatsapp-cloud.md#step-3-let-the-agent-send-messages).
- Media that has a web address, which goes out as an MMS. Twilio downloads it.
- For a file on your computer, the file name and the caption as text. Twilio needs a web address to send the file itself.

## Set up the gateway

You need these values from the [Twilio Console](https://console.twilio.com/):

- your Account SID, which starts with `AC`
- your Auth Token
- a Twilio phone number that can send SMS, with the country code first

Run the gateway wizard, select SMS (Twilio) and enter the values:

```bash
reformed gateway setup
```

The wizard saves the settings in `config.yaml` in the agent's home folder, which is `~/.reformed-agent` by default. You can also write them yourself:

```yaml
platforms:
  sms:
    enabled: true
    account_sid: "ACxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"
    auth_token: "your auth token"
    from_number: "+15551234567"
```

Keep this file private, because it holds a secret.

Then start the gateway:

```bash
reformed gateway start
```

## Choose who gets scheduled results

Give a scheduled job the delivery target `sms:+15559876543`. To use plain `sms` as the target, set the phone number in the environment variable `SMS_HOME_CHANNEL`.

The gateway reads these 3 settings from `config.yaml` only. You do not need to set a webhook in Twilio.

## The telephony skill

The optional telephony skill uses Twilio too, but it keeps its own settings. It does not read the ones in `config.yaml`.

## Troubleshooting

| Problem | What to do |
|---------|------------|
| `SMS is enabled but account_sid/auth_token/from_number is incomplete` | Set all 3 values under `platforms.sms`, or run `reformed gateway setup`. |
| `Twilio API error` | Read the rest of the message, which comes from Twilio. The number may be wrong, or a trial account may not be allowed to message it. |
| `Twilio send failed` | The gateway got no reply. The message may still have been sent, so check the Twilio log before you send it again. |
