# Accounts and access

The living specification of accounts, sign-in and sessions, the directory (LDAP), rights: what Cratarr does now, one rule at a
time. A rule cites the decision it comes from; a rule not built yet carries its target version ("Planned: 0.20") until it ships.

## Rules

Not written yet: the rules move here from the decisions and the plan's scenarios, area by area; outside sources first.

### ACC-1 Cratarr's own sign-in keeps only a hash

An account's password for Cratarr's own sign-in is kept only as an Argon2id hash, with the same settings as the directory's
verifiers ([decision 0040](../../decisions/0040-directory-sign-in.md)), never the password. The accounts are Cratarr's own,
apart from the Subsonic adapter: the page, the apps and the adapter all ask one account service, and the adapter holds no
accounts of its own.

Planned: 0.21.

- **Given:** an account made on 0.19, whose password is kept for the Subsonic login.
- **When:** it signs in to the page on 0.20.
- **Then:** it is checked against the hash, which the upgrade made from the kept password.
- **Never:** a password logged, shown, or kept in the user data or its backups; an account the adapter knows that the page
  does not.

From: [0.20](../../versions/0.20.md)'s foundation (accounts apart from the Subsonic adapter, one-way hashes for Cratarr's own
sign-in); [decision 0030](../../decisions/0030-cratarr-serves-opensubsonic.md) (the classic login needs the password). The
owner, 2026-12-07 (by question): every account hashed at the upgrade.

### ACC-2 Subsonic apps sign in with a key

Each account can have OpenSubsonic API keys, one per app, each named, shown once when made and kept only as a hash. An app
signs in with its key and can be cut off alone by deleting its key. A key acts as its account, with its rights. The person
makes and deletes their own keys, and an administrator can do both for anyone (a lost phone). A directory account (decision
0040) has keys too: the classic login can never work for it, so keys are its only way into Subsonic apps.

Planned: 0.21.

- **Given:** an account with keys for two apps.
- **When:** one key is deleted.
- **Then:** that app is refused at its next request, and the other app goes on.
- **Never:** a key shown again after it was made; a key that does more than its account may.

From: [0.20](../../versions/0.20.md)'s foundation (OpenSubsonic API keys); [decision
0030](../../decisions/0030-cratarr-serves-opensubsonic.md) ("API keys can follow"). The owner, 2026-12-07 (by question):
directory accounts have keys; the person and an administrator make and delete them.

### ACC-3 "Subsonic apps use my password", on by default

An account's setting "Subsonic apps use my password" is on by default, so every Subsonic app that signs in with a password
today goes on working. While it is on, the password is kept as the classic login needs it, apart from the user data, as
[decision 0030](../../decisions/0030-cratarr-serves-opensubsonic.md) has it. Turned off, the kept password is deleted, and only
API keys sign in to the adapter.

Planned: 0.21.

- **Given:** an account with the setting on and an app that signs in with the password's token.
- **When:** 0.20 starts.
- **Then:** the app signs in as before.
- **When:** the person turns the setting off.
- **Then:** the kept password is gone, the app is refused, and an app with a key goes on.
- **Never:** Subsonic compatibility lost by the upgrade; a password kept for an account with the setting off.

From: [0.20](../../versions/0.20.md)'s foundation ("Subsonic apps use my password" on by default, so no Subsonic compatibility
is lost). The owner, 2026-12-07 (by question): a switch per account.

## History

The decisions and scenarios this area's rules came from, linked as they move here.

- ACC-1 to ACC-3: [0.20](../../versions/0.20.md)'s foundation (accounts apart from the Subsonic adapter); [decision
  0030](../../decisions/0030-cratarr-serves-opensubsonic.md); [decision 0040](../../decisions/0040-directory-sign-in.md).
