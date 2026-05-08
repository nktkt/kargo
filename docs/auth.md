# Custom Maven Registry Authentication (v0.3)

This guide covers how to configure authentication for private Maven repositories
declared in `kargo.toml`. It covers the schema, the `auth = "..."` string
syntax, environment-variable overrides, security best practices, and the wire
format kargo uses when talking to a registry.

## 1. Manifest schema

Authentication lives on each `[[repositories]]` entry:

```toml
[[repositories]]
name = "internal"
url  = "https://nexus.example.com/repository/maven-public"
auth = "env:NEXUS_TOKEN"
```

| Field  | Type   | Required | Description                                         |
| ------ | ------ | -------- | --------------------------------------------------- |
| `name` | string | yes      | Local identifier. Used in env-var overrides.        |
| `url`  | string | yes      | Base URL of the Maven registry.                     |
| `auth` | string | no       | Auth specifier. Defaults to `"none"` when omitted.  |

The `name` must be unique across all repositories in the manifest and is
matched case-insensitively when resolving env-var overrides (see section 3).

## 2. Auth string syntax

The `auth` field is a single string of the form `<scheme>:<payload>`. Three
schemes are supported:

### `env:VAR` — read from environment

```toml
auth = "env:NEXUS_TOKEN"
```

Kargo reads `$NEXUS_TOKEN` at resolve/fetch time and treats the value as
either:

- **Bearer token** (no colon in the value), e.g. `glpat-xxxxxxxx`, or
- **Basic credentials** of the form `user:pass`, split on the **first** colon.
  Subsequent colons remain in the password — useful for tokens like
  `ci-bot:abc:def` (user `ci-bot`, password `abc:def`).

This is the recommended scheme for both local development and CI.

### `basic:user:pass` — literal HTTP Basic (discouraged)

```toml
auth = "basic:ci-bot:s3cret"     # do not commit this to git
```

The credentials are stored in plaintext in `kargo.toml`. Kargo accepts the form
for quick experiments, but it should not be checked into version control. Treat
any commit containing `basic:` as a credential leak and rotate immediately.

### `none` — no authentication

```toml
auth = "none"     # explicit; same as omitting the field
```

Used for public mirrors and is the default when `auth` is absent.

## 3. CLI / environment override

Any repository's auth can be overridden at runtime by setting:

```
KARGO_REPO_<UPPERCASED_NAME>_TOKEN
```

The override takes precedence over whatever is written in `kargo.toml`. The
name segment is the repository's `name` field, uppercased, with `-` replaced by
`_`. The value follows the same `bearer-or-user:pass` rule as `env:` payloads.

Example — override the `internal` repo from section 1:

```bash
export KARGO_REPO_INTERNAL_TOKEN="glpat-xxxxxxxx"
kargo build
```

For a repo named `corp-snapshots`:

```bash
export KARGO_REPO_CORP_SNAPSHOTS_TOKEN="ci-bot:s3cret"
```

This is the preferred mechanism in CI: keep `auth = "env:..."` in the manifest
for local dev, then inject `KARGO_REPO_*_TOKEN` from your CI's secret store
without touching the file.

## 4. Security best practices

- **Never commit `auth = "basic:..."` to git.** Use `env:` instead. Add a
  pre-commit hook or CI grep (`grep -R 'basic:' kargo.toml`) if your team
  needs a guardrail.
- **Prefer OS keychain wrappers** over shell rc files for local dev. On macOS:

  ```bash
  # Store once
  security add-generic-password -a "$USER" -s nexus-token -w 'glpat-xxxx'

  # Load on demand (e.g. in your shell init or a direnv .envrc)
  export NEXUS_TOKEN=$(security find-generic-password -a "$USER" -s nexus-token -w)
  ```

  Pair this with `auth = "env:NEXUS_TOKEN"` in the manifest.
- **Rotate compromised tokens immediately.** If a `basic:` value or a leaked
  env var ends up in git history, rotate the token at the registry — `git
  filter-repo` does not help once a push has happened.
- **kargo never logs or echoes the token.** Resolved credentials are held in
  memory only. URLs in error messages are sanitized: a 401 from
  `https://user:pass@nexus.example.com/...` is reported as
  `https://***@nexus.example.com/...`.

## 5. How auth is sent over the wire

Resolved credentials are attached to every HTTP request to the repository's
`url` (and only that origin). Kargo never forwards credentials on cross-origin
redirects.

| Resolved value         | Header sent                                  |
| ---------------------- | -------------------------------------------- |
| Bearer (no colon)      | `Authorization: Bearer <token>`              |
| Split `user:pass`      | `Authorization: Basic <base64(user:pass)>`   |
| `none`                 | no `Authorization` header                    |

The base64 payload is standard RFC 4648 with no line wrapping.

## 6. Troubleshooting

**`401 Unauthorized` / `403 Forbidden` from the registry**

The token resolved but the server rejected it. Check:

1. Is the env var actually set in the shell that ran `kargo`? Run `env |
   grep NEXUS_TOKEN` (or whatever you named it).
2. Does the token have read access to the specific path? Many Nexus/Artifactory
   setups require per-repo grants.
3. If you're using `KARGO_REPO_<NAME>_TOKEN`, confirm the name matches —
   `kargo --debug fetch` prints which override (if any) was applied.

**`error: env var NEXUS_TOKEN referenced by repository "internal" is not set`**

The manifest declared `auth = "env:NEXUS_TOKEN"` but the variable is missing
or empty. Either export it, or set the corresponding
`KARGO_REPO_INTERNAL_TOKEN` override.

**`error: malformed auth string "envNEXUS_TOKEN" for repository "internal"`**

The `auth` field must contain a `:`-separated scheme. Valid forms:

```toml
auth = "none"
auth = "env:VAR_NAME"
auth = "basic:user:pass"
```

Anything else — including stray quotes, trailing whitespace, or unknown
schemes like `bearer:...` — is rejected at manifest parse time.
