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
