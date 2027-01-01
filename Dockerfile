# The screen
FROM node:24-bookworm-slim AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
# Where the screen reads the number of the release.
COPY Cargo.toml /
RUN npm ci --ignore-scripts --no-audit --no-fund
COPY web .
# The services of the store, which the screen and the program read from one list.
COPY crates/core/src/services.json /crates/core/src/
COPY crates/store/src/shapes.json crates/store/src/said.json /crates/store/src/
RUN npm run build

# The program, with the screen inside
FROM rust:1.100.1-bookworm AS program
WORKDIR /source
COPY Cargo.toml Cargo.lock ./
COPY docker/sherpa-lib docker/notices docker/
RUN docker/sherpa-lib /sherpa > /sherpa.dir
COPY crates crates
RUN --mount=type=bind,from=web,source=/web/node_modules,target=/modules docker/notices /modules > /NOTICES.txt
# What the program takes inside from the folder of the screen, by its place there.
COPY web/content-security-policy.txt web/
# The page of a form is drawn with the colours of the screen.
COPY web/src/app.css web/src/
# The window of a site draws the bot with the shapes of the screen.
COPY web/src/ui/Bot.svelte web/src/ui/
# The skills of the store are tried against the server's own rules.
COPY web/src/lib/words/pages/store-skills-pt.json web/src/lib/words/pages/
COPY web/src/lib/words/pages/store-skills-en.json web/src/lib/words/pages/
COPY web/src/lib/words/pages/help-pt.json web/src/lib/words/pages/
COPY web/src/lib/words/pages/help-en.json web/src/lib/words/pages/
COPY web/src/lib/words/pages/help-es.json web/src/lib/words/pages/
COPY --from=web /web/dist /screen
RUN SHERPA_ONNX_LIB_DIR=$(cat /sherpa.dir) ANARCHY_WEB=/screen cargo build --release --locked \
    --bin anarchy-bot --bin anarchy-voice --features anarchy-voice/sherpa \
    && cp target/release/anarchy-bot target/release/anarchy-voice /

FROM node:24-bookworm-slim
# `--build-arg BROWSER="chromium fonts-liberation"` makes the variant that gives agents a browser.
# The ordinary image has none, and weighs nothing more for it.
ARG BROWSER=""
# What the agents work with, and an init that takes care of the processes they leave behind.
# The server is `anarchy`. The agents are `node`, who has the number most people have on their
# own machine, so that what they write in the projects belongs to that person.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates git ripgrep tini tzdata $BROWSER \
    && rm -rf /var/lib/apt/lists/* \
    && npm install --global --no-audit --no-fund @anthropic-ai/claude-code@2.1.354 @openai/codex@0.179.0 \
    && npm cache clean --force \
    && useradd --system --uid 10001 --no-create-home --home-dir /nonexistent anarchy \
    && install -d -o anarchy -g anarchy -m 711 /data \
    && install -d -o anarchy -g anarchy -m 700 /data/private \
    && install -d -o anarchy -g anarchy -m 711 /data/files \
    && install -d -o node -g node /projects
COPY linux/start linux/as-agent /usr/local/bin/
RUN mkdir /usr/local/agent \
    && ln -s /usr/local/bin/as-agent /usr/local/agent/claude \
    && ln -s /usr/local/bin/as-agent /usr/local/agent/codex \
    && ln -s /usr/local/bin/as-agent /usr/local/agent/bash \
    && ln -s /usr/local/bin/as-agent /usr/local/agent/find \
    && ln -s /usr/local/bin/as-agent /usr/local/agent/run \
    && if command -v chromium > /dev/null; then ln -s /usr/local/bin/as-agent /usr/local/agent/chromium; fi
# What the installer of a server gives instead of the stage above: a folder with the program already
# packed, so that a small server compiles nothing.
COPY --from=program /anarchy-bot /anarchy-voice /usr/local/bin/
COPY LICENSE.md /usr/share/doc/anarchy-bot/
COPY --from=program /NOTICES.txt /usr/share/doc/anarchy-bot/
WORKDIR /projects
VOLUME ["/data", "/projects", "/home/node"]
EXPOSE 4317 4318
HEALTHCHECK --interval=30s --timeout=6s --start-period=10s CMD ["anarchy-bot", "health"]
ENTRYPOINT ["tini", "--", "start"]
