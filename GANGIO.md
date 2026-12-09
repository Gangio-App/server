# Gangio fork of the Stoat backend

Based on stoatchat/stoatchat `v0.11.1`. Only the API (`revolt-delta`) is built from here;
the other services still use the upstream images.

## Changes
- **DMs between people who share a server.** Upstream only lets friends open a DM.
  Here anyone with a mutual server (or group) can, and Gangio's client puts DMs from
  non-friends into *Message requests*.
  A user can limit DMs to friends only; that is stored as bit `1 << 12` in `users.flags`
  (set by Gangio's admin service).
  See `crates/core/permissions/src/impl.rs` and `crates/core/database/src/util/permissions.rs`.

- **Data messages in calls.** Call tokens allow data messages for everyone, because the
  client's end-to-end encryption exchanges keys over them (`crates/core/database/src/voice/`).

## Image
`ghcr.io/gangio-app/api:gangio`, built by `.github/workflows/api-image.yml` on every push to `gangio`.
