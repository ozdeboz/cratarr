# How to reach Cratarr from outside your home

Behind a reverse proxy with HTTPS, Cratarr can be reached from anywhere, its sign-ins travel encrypted, and the web app can be
installed.

## Before you start

- Cratarr running, [with its first account made](run-cratarr-with-docker-compose.md).
- A reverse proxy (Caddy, Traefik, nginx or another) with a certificate for the address you will use.

## Steps

1. **Send the proxy's traffic to Cratarr's port 8080.** The web app, Cratarr's API and OpenSubsonic (`/rest`) all answer there.
   Port 1704 (playing in step) is for players on your home network and stays off the proxy.

2. **Make sure Cratarr believes the proxy.** Cratarr takes the client's address that a proxy forwards (`X-Forwarded-For`) only
   from a proxy it trusts. A proxy on a local address (the same computer, its Docker network, your home network) is trusted
   already: there is nothing to do. A proxy anywhere else is named in Settings → Authentication → Trusted proxies, or in
   [`CRATARR_PROXIES`](../reference/configuration.md#environment).

3. **Check what counts as your home network.** Shared devices and the guest page are for your home network: the local addresses,
   and any named in Settings → Authentication → Home networks. Name yours there if it uses other addresses.

4. **Optionally, let the proxy check sign-ins with Cratarr.** Every request to Cratarr needs a sign-in already. A proxy can also
   ask Cratarr to check one for it, at `/api/auth/check`: Caddy's `forward_auth`, Traefik's `forwardAuth` or nginx's
   `auth_request` ([signing in](../reference/api.md#signing-in)).

5. **Open Cratarr at its HTTPS address** and sign in. Over HTTPS the browser offers to install the web app.

## Next

- Point the [Android app, the desktop app and any Subsonic app](../../README.md#apps) at the HTTPS address.
