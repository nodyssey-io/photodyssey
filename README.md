# Photodyssey

A web application to organise and annotate a photo collection with links and references, in the spirit of Obsidian and Logseq. Original photos are indexed where they are and never modified.

The design is described in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Run it locally

You need Rust, Node.js, [`just`](https://just.systems) and the media tools:

```
brew install vips ffmpeg exiftool jpeg-xl
```

Then, from the root of the repository:

```
just install
cp .env.example .env        # then set PHOTODYSSEY_SOURCE_ROOTS to where your photos are
just create-account alice "Alice"
just backend                # in a first terminal
just frontend               # in a second one
```

Open http://localhost:5173 (not `127.0.0.1`), sign in, and add a source directory in the settings.

## Configuration

The server reads `PHOTODYSSEY_*` environment variables, and a `.env` file found in the current directory or one of its parents. The environment wins over the file. [.env.example](.env.example) describes every variable with its default value.

Share links are made with `PHOTODYSSEY_ADMIN_BASE_URL`, or with `PHOTODYSSEY_SHARE_BASE_URL` when guests come through another host name, which then never serves the admin side. Guests can only open a link if that address reaches the server from where they are.

The database, which holds all annotations, is in `.development-data/` unless `PHOTODYSSEY_DATA_DIRECTORY` says otherwise.

## Deploy with Docker

One image holds the server, the built frontend and the media tools. It is published for amd64 and arm64 as `ghcr.io/nodyssey-io/photodyssey`: `latest` follows `main`, and `v*` tags give numbered versions. [deploy/compose.yaml](deploy/compose.yaml) is an example deployment:

```
cd deploy
cp .env.example .env        # then set PHOTOS_DIRECTORY and ADMIN_BASE_URL
docker compose pull
docker compose run --rm photodyssey account create --username alice --display-name "Alice"
docker compose up -d
```

The server listens on http://127.0.0.1:8080 of the host: put a reverse proxy or a tunnel in front of it for HTTPS, keeping the `Host` header. Then add `/photos`, or a directory inside it, as a source in the settings.

To build the image from the sources instead: `docker build -t ghcr.io/nodyssey-io/photodyssey:latest .`, from the root of the repository.

The `data` volume holds the database, with all the annotations: back it up. The container runs as user 1000, which must be able to read the photos.
