# ProtoCal

ProtoCal is a Discord bot that turns forum posts into events. It runs at https://protocal.tsx.lt.

It is written in Rust with [twilight](https://github.com/twilight-rs/twilight), a Discord library. One process holds the gateway connection, serves the event pages and feeds over HTTP, and ends events on a timer.

## Setting it up in a server

1. Invite the bot with the Add to a server button on its homepage. The link asks for the `bot` and `applications.commands` scopes and these permissions: Manage Roles (it creates the event roles and hands them out), Pin Messages (it pins messages), and Manage Threads (it renames posts when an event's name is edited). It also needs to view channels, send messages in forums and posts, read message history and add reactions.
2. Set a default reaction on each forum that should hold events. The bot uses it as the attend reaction. A post in a forum without one is not made an event.
3. Run `/config` as someone with Manage Server. The link opens the settings page, where you pick the event forums and, for each one, an announce role, where to announce, a review channel, and whether staff skip review. A role that is not mentionable is only pinged if the bot has Mention @everyone, @here and All Roles where it announces.

## What it does

When a post is made in an event forum, the bot creates a role named `Event: <post name>`. It pins the first message. It gives the role to the post's author and to anyone who reacted before (the first 100 reactions). If the forum has an announce role, it then posts a message that is only a ping of that role, in the post, or in the forum's announce channel with a link to the post. A role mention inside a post only reaches a limited number of the role's members (Discord marks the message `FAILED_TO_MENTION_SOME_ROLES_IN_THREAD`), so a big role needs the channel.

Reacting to the first message with the default reaction gives the role. Removing the reaction takes it away.

While an event runs:

- Changing its status, date or place posts a note that pings the event role. Other changes, a rename included, post "The details were updated." without a ping.
- Renaming the post renames the event role.
- A message that pings the event role is pinned. If it replies to a poll or a bot message, that message is pinned as well.
- Deleting the post deletes the event: its role, its list of who joined, and its place in the feeds.
- Locking the post deletes only the role, and reacting does nothing while it is locked. The event stays in the feeds and in `/mycalendar`.
- A week after an event's last date its role is deleted and reacting does nothing; the event stays in the feeds. The date check runs at start and every 15 minutes.

### Posting an event

- `/event new` opens a form with Name, Date, Place and Description. Date takes a start and an optional end, written loosely: `12 October 18:00`, `12.10 18:00 - 22:00`, `2026 10 22`, `5-7 December`, `saturday 19:00`, `2026-12` for a month, with month and weekday names in English, Lithuanian or Turkish. A year left out is the next one that puts the date ahead, and an end time earlier than the start is on the next day. Times are in Europe/Vilnius unless the value ends in another zone in brackets, such as `2026-12-05 18:00 [Europe/London]`. A form that does not read comes back with the reason and a Fix it button that reopens it with the same values.
- `/event register`, run inside a post someone made by hand, makes that post an event.
- `/event send-new-button` posts a New event button in the channel it is run in. Pressing it does what `/event new` does, with the forum already picked if one was given.
- An event the bot posted has a View button and an Edit button. Edit offers Edit on Discord (the same form) and Edit via App (the editor on eventsl.ink). Organizers and moderators can edit.
- An event can be part of another, such as a meetup at a convention. That is set in Edit via App and saved as a `parent` relation, and the post shows the other event's name and dates. The other event's link is fetched when it is first saved, and a save whose link is not an Open Evnt event is refused.

### Review

A forum with a review channel is screened. A post made with `/event new` by someone without Manage Threads goes to that channel as a request. Staff skip review by default; the Staff skip review switch under the review channel in `/config` turns that off for a forum, and then staff posts go to review too. The switch is saved even while no review channel is set, and does nothing until one is. Moderators (people with Manage Threads in the forum) can Approve, Edit, Reply or Deny it. Reply sends the host a message, up to 1500 characters, in their DM as an answer to the bot's DM about the request. A denial can carry a reason, up to 300 characters, and the host sees it.

The host can edit the request, withdraw it, or send it again after a denial. A host edit posts the card again at the bottom of the review channel and deletes the old one, so moderators see it as a new message. When the bot could not DM the host, `/event new` and the New event button first list that host's open requests in the server, with their state and buttons, and a New event button under them. Editing or withdrawing one from that list redraws the list. A request whose event date has passed is removed. A request still waiting is marked as expired first.

A post made directly in a screened forum by someone who would go to review (everyone without Manage Threads, and staff too when Staff skip review is off) is not made an event. The bot says so in the post, and a moderator can make it one with `/event register`.

### Calendars

`/mycalendar` sends a private link to the events you joined (reacted to, or have the role for) and can see. Past events stay in it after their role is deleted. It opens in the eventsl.ink viewer. The link does not expire. `new:true` replaces it, and the old one stops working.

## Commands

| Command | Who can use it | What it does |
| --- | --- | --- |
| `/config` | Manage Server | Private link to the settings page. It works for an hour, and only while you can still manage the server. |
| `/event new [forum]` | Anyone who can post in an event forum | Opens the event form. Without `forum`, you pick the forum from a list. |
| `/event register` | The poster, or a moderator | Makes the post you run it in an event. In a screened forum, moderators only, whatever Staff skip review says. |
| `/event send-new-button [forum] [text] [emoji] [color]` | Moderators | Posts a New event button in this channel. With `forum`, the button opens the form for that forum. `text` (up to 80 characters), `emoji` (a standard one or one from the server) and `color` (blurple, grey, green or red) change how it looks. |
| `/mycalendar [new]` | Anyone, in a server or in a DM with the bot | Private link to your events. `new` replaces the link. |

## Web

The HTTP server serves these paths:

- `/`: the homepage, with the invite link.
- `/events/<link id>.evnt.json`: one event. The link id is random, so only people given the link can open it: it is behind the post's View button.
- `/forums/<link id>.json`: the events of an event forum, as an index, also behind a random link id. The settings page shows the link.
- `/calendars/<token>.json`: the `/mycalendar` index. Its events point at their `/events/<link id>.evnt.json`, the same link as everywhere else.
- `/config/<token>`, `/edit/<token>` and `/edit/return`: the pages behind the links the bot sends.
- `/fonts/lexend.woff2`: the font the pages use.

Event documents use the Open Evnt format, media type `application/vnd.evnt+json`. The feed routes send `Access-Control-Allow-Origin: *`. Other paths return 404.

## Running

Needs Rust 1.88 or newer, for edition 2024 and let chains.

```sh
cargo build --release
cargo run                       # bot and web server
cargo run -- publish            # slash commands to DISCORD_GUILD_ID
cargo run -- publish --global   # slash commands everywhere
cargo test
```

- The bot does not publish commands when it starts. Run `publish` after changing a command's name, options or description.
- The bot asks for the Message Content intent, to tell a message that is only a role ping from one with text. Switch it on in the Developer Portal under Bot, Privileged Gateway Intents; Discord refuses the gateway connection without it.
- The bot asks for the Server Members intent. Switch it on in the same place; without it Discord refuses the gateway connection with close code 4014.
- Without `DISCORD_BOT_TOKEN`, the process logs an error and serves only the web pages.
- The web server listens on `127.0.0.1:8660` by default. Put a TLS reverse proxy in front of it and set `PROTOCAL_PUBLIC_URL` to the public address, since the links and feed URLs are built from it.

Settings come from environment variables. A `.env` file is read too, and a variable that is already set wins.

| Name | Default |
| --- | --- |
| `DISCORD_BOT_TOKEN` | none. The bot does not connect without it. `publish` needs it too. |
| `DISCORD_APP_ID`, `DISCORD_GUILD_ID` | Used by `publish` only. `DISCORD_GUILD_ID` is not needed with `--global`. |
| `DATABASE_URL` | `file:./data/protocal.db` |
| `PROTOCAL_HTTP_HOST` | `127.0.0.1` |
| `PROTOCAL_HTTP_PORT` | `8660` |
| `PROTOCAL_PUBLIC_URL` | `http://localhost:<port>` |
| `PROTOCAL_EDITOR_URL` | `https://eventsl.ink/edit` |
| `PROTOCAL_VIEWER_URL` | `https://eventsl.ink/event` |
| `PROTOCAL_INDEX_VIEWER_URL` | `https://eventsl.ink/index` |
| `LOG_LEVEL` | `info`. A log filter, such as `protocal=debug`. |

The database is SQLite at `DATABASE_URL`, and its folder is created at start. The schema is the one the TypeScript version used. On open, the bot renames `meets`, `meet_forums` and `meet_requests` to `events`, `event_forums` and `event_requests` when the new names are not there yet, and adds `event_forums.review_channel_id` and `event_forums.staff_skip_review` (on for existing forums) if they are missing. Buttons posted under the old `meet-` ids still work.

The web pages use Lexend 1.007, built into the binary from `assets/fonts/Lexend.woff2` and served at `/fonts/lexend.woff2`. It is under the SIL Open Font License, in `assets/fonts/OFL.txt`. The `+N` on organizer pictures uses Lexend SemiBold from `assets/fonts/Lexend-SemiBold.ttf`, under the same license.
