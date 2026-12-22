# Clusters

This guide is for admins. Proxy mode is not built yet (milestone 0.6.0): today an instance runs alone, and a cluster can only prepare its certificates.

## Make the certificates

Each instance of a cluster has a name (1 to 63 of `a-z`, `0-9` and `-`), a role (proxy or game) and a certificate. One command makes the cluster CA, if the folder has none, and the certificates:

```sh
loam-server certs cluster-certs --proxy proxy-1 --game game-1 --game game-2
```

| File | What it is | Where it goes |
|---|---|---|
| `ca.pem` | The CA certificate | Every instance |
| `ca.key` | The CA key, which makes new certificates | Nowhere: keep it off the instances |
| `<name>.pem` | An instance's certificate | That instance |
| `<name>.key` | Its private key | That instance only |

Run the command again with the same folder to add an instance. It never overwrites a file. Certificates are valid for 365 days, or `--days <n>`; the CA for 10 years. Keys are created readable by their owner only (on Windows, restrict the folder yourself).

To replace a certificate before it expires, delete that instance's two files, run the command again, copy the new files and restart the instance. There is no revocation: if a key leaks, delete the whole folder, make a new CA and replace every certificate.

## The link

Instances talk over TCP with mutual TLS 1.3. Keep the link port on a private network. Instances of the current and the previous version of a release can talk to each other, so upgrade one instance at a time. Keep the clocks in step (NTP): a signed player identity is refused when it is over 30 seconds old or over 5 seconds ahead, and a game instance accepts none for its first 5 seconds.
