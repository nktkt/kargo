# with-custom-registry

This example shows how to configure a private Maven repository
(here, an internal Nexus) alongside Maven Central, using the
`auth` field introduced in kargo v0.3.

## How auth strings are read

In `kargo.toml`, each `[[repositories]]` entry may include an
`auth` field with the form `env:VAR_NAME`. At resolve time, kargo
reads the value of the named environment variable and uses it as
a bearer token in the `Authorization` header. If the variable is
unset or empty, kargo errors out before any network request.

## Setting the env var

Pull the secret from your OS keychain rather than pasting it into
your shell history:

```sh
export NEXUS_TOKEN=$(security find-generic-password -s nexus -w)
kargo build
```

On Linux, the equivalent is `secret-tool lookup service nexus`.

## Security notes

Tokens are never written to logs and never embedded in error
messages. A failed fetch reports the repository name and HTTP
status only; the token bytes never leave the in-memory client.

## Override hierarchy

If both are present, the env-var override wins:

1. `KARGO_REPO_<NAME>_TOKEN` (e.g. `KARGO_REPO_INTERNAL_NEXUS_TOKEN`)
2. The `auth` field in `kargo.toml`
