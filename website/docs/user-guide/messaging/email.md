---
sidebar_position: 7
title: "Email"
description: "Send scheduled job results from Reformed Agent by email"
---

# Email Setup

Reformed Agent sends email through your provider's SMTP server.

:::warning Sending only
The gateway does not receive email messages. You cannot chat with the agent, run a command or approve an action from email. To chat, use a platform that can receive messages, such as [Telegram](telegram.md).
:::

## What it can send

- The results of scheduled jobs that deliver to `email`.
- Messages that the agent sends with its `send_message` tool, which is off by default. [Turn it on](whatsapp-cloud.md#step-3-let-the-agent-send-messages).
- Files from your computer, as attachments.

Each message has the subject `Hermes Agent`. The text goes out as the agent wrote it, so Markdown symbols can appear.

## Set up the gateway

You need an email account for the agent. A separate account is safer than your own. Note:

- the address and the password. If the account uses 2-step verification, most providers need an app password. Google explains its own in [App Passwords](https://myaccount.google.com/apppasswords)
- the SMTP host, such as `smtp.gmail.com`, and its port, which is 587 unless you change it
- the IMAP host, such as `imap.gmail.com`. The adapter does not start without it, although the gateway reads no email

Run the gateway wizard, select Email and enter the values:

```bash
reformed gateway setup
```

The wizard saves the settings in `config.yaml` in the agent's home folder, which is `~/.reformed-agent` by default. You can also write them yourself:

```yaml
platforms:
  email:
    enabled: true
    username: "agent@example.com"
    password: "your app password"
    imap_host: "imap.example.com"
    smtp_host: "smtp.example.com"
    smtp_port: 587
```

Keep this file private, because it holds a secret.

Then start the gateway:

```bash
reformed gateway start
```

## Choose who gets scheduled results

Give a scheduled job the delivery target `email:you@example.com`. To use plain `email` as the target, set the address in the environment variable `EMAIL_HOME_CHANNEL`.

The gateway reads the address, the password and the 2 hosts from `config.yaml` only.

## Troubleshooting

| Problem | What to do |
|---------|------------|
| `Email is enabled but imap/smtp/username/password is incomplete` | Set all 4 values under `platforms.email`, or run `reformed gateway setup`. |
| Your provider refuses the password | Use an app password, not the one you sign in with. |
| The email does not arrive | Look in the spam folder, then check the address in the delivery target. |
