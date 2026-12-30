# Dojo server

The ranking of Code Dojo. It is optional: Dojo works without it, and nothing is sent until you sign in.

- **You sign in with GitHub.** We ask GitHub for no permissions. We only take your user name and account number.
- **The server asks the questions.** It checks the answers and keeps the days, so you cannot change your score by hand.
- **We keep little.** Your name and number, your topics and your answers. Never your code. You can leave and delete it all.

Everyone starts at zero here. Only the first right answer of a topic and repeats on their day count.

## Parts

```text
src/Dojo.Domain           the rules: steps, repeats, points, which question comes next
src/Dojo.Application      what the server does: sign in, ask, check, rank
src/Dojo.Infrastructure   PostgreSQL, the question packs and GitHub
src/Dojo.Api              the web addresses and the ranking page
tests/Dojo.Tests          the rules, and the real server on a real PostgreSQL (needs Docker)
```

Each part knows only the ones above it. `Dojo.Domain` knows nothing about databases or the web.

## Run it on your computer

You need .NET 10 and Docker.

```bash
docker run -d --name dojo-db -p 127.0.0.1:5433:5432 -e POSTGRES_USER=dojo -e POSTGRES_PASSWORD=dojo -e POSTGRES_DB=dojo postgres:16-alpine
dotnet run --project src/Dojo.Api      # http://127.0.0.1:5179
dotnet test
```

To sign in you need a GitHub OAuth app with the callback URL `http://127.0.0.1:5179/sign-in/github`. Keep its keys out
of the repository:

```bash
dotnet user-secrets --project src/Dojo.Api set GitHub:ClientId <id>
dotnet user-secrets --project src/Dojo.Api set GitHub:ClientSecret <secret>
```

## Addresses

| Address | What it does |
| --- | --- |
| `POST /sign-in` | Starts a sign-in: the link to open and the code to compare |
| `POST /sign-in/{id}/session` | Asks if it is done. 202: not yet, 200: the key, 410: start again |
| `POST /questions/next` | The next question, or 204 when there is nothing today |
| `POST /questions/{id}/answer` | Checks the answer |
| `GET /ranking?track=dotnet` | The best 100, of one roadmap or of all. Everyone can read it |
| `GET /me`, `DELETE /me` | Your place; leave and delete everything |
| `DELETE /session` | Signs out |

## Put it online

You need a server with Docker, and a name that points to it. A free subdomain is enough. Caddy gets the HTTPS
certificate by itself, so ports 80 and 443 must be open.

```bash
cp .env.example .env      # fill it in; never commit it
docker compose --profile https up -d --build
```

If nginx already runs there, leave out `--profile https` and use [nginx.conf.example](nginx.conf.example).

The ranking page is then at `https://<SITE>/`.
