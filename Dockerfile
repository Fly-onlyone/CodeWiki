# CodeLore backend image. Serves the HTTP API only; there is no web frontend.
#
#   docker build -t codelore .
#   docker run --rm -p 127.0.0.1:7411:7411 \
#     -e CODELORE_TOKEN=<secret> \
#     -v codelore-data:/data \
#     -v /path/to/repos:/repos \
#     codelore
#
# Then register a repository by its path inside the container, for example
# /repos/my-project, and point the app or MCP bridge at it with
# CODELORE_URL=http://127.0.0.1:7411 and the same CODELORE_TOKEN.
#
# The image is published as ghcr.io/<owner>/codelore and, unchanged, as
# ghcr.io/<owner>/codewiki. The program is `codelore`; `codewiki` beside it is
# a symlink to it, so a pinned CodeWiki image's `--entrypoint codewiki` and
# the action's old calls keep working. The CODEWIKI_* variables are still read.

FROM rust:1-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates ./crates
# Cargo reads every [patch] of the workspace, even for a crate that does not
# use it.
COPY vendor ./vendor
RUN cargo build --release --locked -p codelore

FROM debian:bookworm-slim
# git reads HEAD for change detection; ca-certificates lets API providers be reached.
RUN apt-get update \
    && apt-get install -y --no-install-recommends git ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --create-home --uid 10001 codelore \
    && mkdir -p /data /repos \
    && chown codelore:codelore /data /repos \
    # Mounted repositories are owned by the host user, which git otherwise refuses.
    && git config --system --add safe.directory '*'
COPY --from=build /src/target/release/codelore /usr/local/bin/codelore
RUN ln -s codelore /usr/local/bin/codewiki
USER codelore
# The old name: a CODELORE_DATA_DIR of the user wins, and so does a CODEWIKI_DATA_DIR
# of a user of the old image name (CODELORE_* is read first).
ENV CODEWIKI_DATA_DIR=/data
VOLUME ["/data"]
EXPOSE 7411
# Listening beyond loopback requires CODELORE_TOKEN; the server refuses to start without it.
ENTRYPOINT ["codelore", "serve", "--host", "0.0.0.0", "--port", "7411"]
