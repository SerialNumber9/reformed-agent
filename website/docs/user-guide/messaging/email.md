---
sidebar_position: 7
title: "Email"
description: "Send email from Reformed Agent over SMTP (send only for now)"
---

# Email Setup

:::warning Send only for now
Reformed Agent can send email, such as cron results, but does not check the inbox: the agent never sees or answers an email.
:::

This guide assumes that you have already run `reformed setup`. If you use a named profile, edit the files in `~/.reformed-agent/profiles/<name>/` instead, and add `--profile <name>` straight after `reformed` in every command in this guide.

## Prerequisites

- **An email account** that can send over SMTP. Use a separate account, not your personal one.
- **An app password** if you use Gmail or another provider that requires one.

### Gmail Setup

1. Turn on 2-Step Verification for your Google Account.
2. Go to [App Passwords](https://myaccount.google.com/apppasswords).
3. Create an app password and copy it. Use it instead of your regular password.

### Outlook / Microsoft 365

The SMTP host is `smtp.office365.com` and the IMAP host is `outlook.office365.com`. Check that your account or organisation still allows a password for SMTP.

### Other Providers

Check your provider's documentation for the SMTP host and port, and whether you need an app password.

## Step 1: Configure Reformed Agent

Merge this into any existing `platforms` section in `~/.reformed-agent/config.yaml`:

```yaml
platforms:
  email:
    enabled: true
    imap_host: "imap.gmail.com"
    smtp_host: "smtp.gmail.com"
    username: "agent@example.com"
    password: ${EMAIL_PASSWORD}
```

Then put the password in `~/.reformed-agent/.env`:

```bash
EMAIL_PASSWORD=your-app-password
```

`reformed gateway setup` can also ask for these values and save them for you.

### Settings

Put these directly under `platforms.email`, not under `extra`:

| Setting | Required | Default | Meaning |
|---------|----------|---------|---------|
| `smtp_host` | Yes | None | SMTP server |
| `smtp_port` | No | `587` | SMTP port |
| `username` | Yes | None | Address that the agent sends from |
| `password` | Yes | None | Password or app password |
| `imap_host` | Yes | None | IMAP server. The adapter does not start without it, even though the gateway does not read the inbox. |

## Step 2: Start the Gateway

```bash
reformed gateway run
```

## Step 3: Send an Email

Leave the gateway running. In another terminal, create a job that names the address:

```bash
reformed cron create --schedule '0 9 * * *' --prompt 'Summarise the latest technology news.' --deliver email:you@example.com
```

This job runs at 9 am UTC each day. If you set `EMAIL_HOME_CHANNEL` in `~/.reformed-agent/.env`, `--deliver email` is enough.

Do not test with `reformed cron run`, which prints the result in the terminal and does not send it.

The agent can also send with its `send_message` tool, which is off by default. [Turn it on](/user-guide/messaging/whatsapp-cloud#step-3-let-the-agent-send-messages), then ask from a chat platform that can receive messages.

## How the Adapter Sends

- **Subject:** `Hermes Agent` for a text message, or the caption for a file. A file without a caption uses `Hermes Agent - Attachment`. You cannot change it in the settings.
- **Files** are sent as attachments.

## Troubleshooting

### The adapter is skipped

The gateway prints the reason at startup. Check that `imap_host`, `smtp_host`, `username` and `password` are all set.

If no other platform starts, the gateway stops with `Gateway startup failed: platforms are enabled but no adapters registered.`

### Emails are not sent

- **Authentication failed:** for Gmail, use an app password, not your regular password.
- **Connection failed:** check `smtp_host` and `smtp_port`.

## Security

- The password is stored in `~/.reformed-agent/.env`, so protect this file with `chmod 600`.
- SMTP on port 465 uses TLS from the start. On any other port, the server must offer STARTTLS, or the email isn't sent.
- The mail server's certificate must be trusted by this computer and match `smtp_host`.
- An SMTP server at a loopback address, such as a mail bridge on `127.0.0.1`, is used without encryption unless the port is 465.
