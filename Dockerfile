# syntax=docker/dockerfile:1

FROM node:22-trixie-slim AS frontend
WORKDIR /source/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci
COPY frontend/ ./
RUN npm run build

FROM rust:1.100-trixie AS backend
WORKDIR /source/backend
# Queries are checked against the committed `.sqlx` directory.
ENV SQLX_OFFLINE=true
COPY backend/ ./
RUN cargo build --release --locked

# The same packages as in continuous integration: those of Debian are too old, HDR images
# need vips 8.19.
FROM mambaorg/micromamba:2 AS media-tools
USER root
RUN micromamba create --yes --prefix /opt/media-tools --channel conda-forge \
        "libvips>=8.19" ffmpeg exiftool \
    && micromamba clean --all --yes

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install --yes --no-install-recommends curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 1000 photodyssey \
    && useradd --uid 1000 --gid 1000 --no-create-home --home-dir /data photodyssey \
    && install --directory --owner photodyssey --group photodyssey /data \
    && install --directory /photos
# The environment only works at the path it was created in.
COPY --from=media-tools /opt/media-tools /opt/media-tools
COPY --from=backend /source/backend/target/release/photodyssey /usr/local/bin/photodyssey
COPY --from=frontend /source/frontend/dist /usr/share/photodyssey/frontend

ENV PATH=/opt/media-tools/bin:$PATH \
    PHOTODYSSEY_LISTEN_ADDRESS=0.0.0.0:8080 \
    PHOTODYSSEY_DATA_DIRECTORY=/data \
    PHOTODYSSEY_SOURCE_ROOTS=/photos \
    PHOTODYSSEY_FRONTEND_DIRECTORY=/usr/share/photodyssey/frontend
USER photodyssey
VOLUME /data
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=30s \
    CMD curl --fail --silent http://127.0.0.1:8080/api/health || exit 1
ENTRYPOINT ["photodyssey"]
CMD ["serve"]
