# LearnAlongAI server

The questions, the ranking and the admin panel of LearnAlongAI. The ranking is optional: your answers stay on your computer until
you sign in.

- **You sign in with GitHub.** We ask GitHub for no permissions. We only take your user name and account number.
- **Your cards count.** The editor sends which option you clicked, and whether the question was about your code. The server
  checks it and keeps the days and the points.
- **We keep little.** Your name and number, your topics and your answers. Never your code. You can leave and delete it all.

What you learned in an editor before you join there comes in too; in each topic, what is further stays. The server cannot check that part, or that a question was really about
your code, so a changed editor could cheat. The rules still allow one step a day for each topic.

## The questions

They are in the database. At each start the server reads `packs/`: new questions come in and old ones follow. What was
changed in the panel stays. Editors download the packs from `/packs/`, so a change reaches everyone with their next update.

The panel is at `/admin`. Only one GitHub account can open it: `ADMIN_GITHUB_ID`. It has four pages:

- **Reports:** what people say about a question. Fix the question, or close the report.
- **Questions:** search, change or hide a question. You can always go back to the one in the packs.
- **Words:** the most used words and pairs. Write "Value Type" for "değer tipi", and all Turkish questions show it.
- **Points:** what a topic's points are multiplied by. The ranking is counted again at once.

## Parts

```text
src/LearnAlongAI.Domain           the rules: steps, repeats, points
src/LearnAlongAI.Application      what the server does: sign in, check answers, rank
src/LearnAlongAI.Infrastructure   PostgreSQL, the question packs and GitHub
src/LearnAlongAI.Api              the web addresses, the ranking page and the panel
tests/LearnAlongAI.Tests          the rules, and the real server on a real PostgreSQL (needs Docker)
```

Each part knows only the ones above it. `LearnAlongAI.Domain` knows nothing about databases or the web.

## Run it on your computer

You need .NET 10 and Docker.

```bash
docker run -d --name learnalongai-db -p 127.0.0.1:5433:5432 -e POSTGRES_USER=dojo -e POSTGRES_PASSWORD=dojo -e POSTGRES_DB=dojo postgres:16-alpine
dotnet run --project src/LearnAlongAI.Api      # http://127.0.0.1:5179
dotnet test
```

To sign in you need a GitHub OAuth app with the callback URL `http://127.0.0.1:5179/sign-in/github`. Keep its keys out
of the repository:

```bash
dotnet user-secrets --project src/LearnAlongAI.Api set GitHub:ClientId <id>
dotnet user-secrets --project src/LearnAlongAI.Api set GitHub:ClientSecret <secret>
dotnet user-secrets --project src/LearnAlongAI.Api set Admin:GitHubId <your account number>
```

## Addresses

| Address | What it does |
| --- | --- |
| `POST /sign-in` | Starts a sign-in: the link to open and the code to compare |
| `POST /sign-in/{id}/session` | Asks if it is done. 202: not yet, 200: the key, 410: start again |
| `POST /answers` | An answer to a card: the server checks it and moves the topic |
| `POST /me/progress` | What you learned in an editor before you joined there; in each topic, what is further stays |
| `GET /me/progress` | What you know now, in the same form: this is how your editors agree |
| `GET /ranking?track=dotnet` | The best 100, of one roadmap or of all. Everyone can read it |
| `GET /ranking?track=dotnet&name=ada` | The players with this in their names, 20 at most, with their places |
| `GET /sample?track=dotnet&rank=junior` | A question to try on the site; `not` is the one shown now |
| `GET /me`, `DELETE /me` | Your place; leave and delete everything |
| `DELETE /session` | Signs out |
| `GET /me/badges` | Your badges and how far you are |
| `PUT`, `DELETE /me/badges/{track}/{rank}` | Show or hide a badge; `language` for a roadmap that has them |
| `GET /b/{code}.svg`, `GET /b/{code}` | A badge its player shows, and its page |
| `GET /packs/index.json`, `GET /packs/{id}.json` | The questions, as editors download them |
| `POST /reports` | Says that a question is wrong. It has your name only if you are signed in |
| `/admin` | The panel; its own addresses are under `/admin/api` |

## Put it online

You need a server with Docker, and a name that points to it. A free subdomain is enough. Caddy gets the HTTPS
certificate by itself, so ports 80 and 443 must be open.

```bash
cp .env.example .env      # fill it in; never commit it
docker compose --profile https up -d --build
```

If nginx already runs there, leave out `--profile https` and use [nginx.conf.example](nginx.conf.example).

The ranking page is then at `https://<SITE>/`.

The [privacy page](src/LearnAlongAI.Api/wwwroot/privacy/index.html) says who runs the server, where it is and how long data is kept. If you
run your own, change it to fit. The server deletes old sign-ins and closed reports by itself. Your web log and your
database backups are up to you: here they go after two weeks and 30 days.
