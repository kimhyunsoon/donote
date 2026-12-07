# 빌드 컨텍스트는 backend/
# 문서 저장소를 git 명령으로 다루고 백업을 ssh 로 보내므로 git 과 ssh 가 있는 Debian 12 를 쓴다
FROM rust:1.99.1-slim-bookworm AS chef
RUN cargo install cargo-chef --version 0.1.78 --locked
WORKDIR /app

FROM chef AS planner
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo chef prepare --recipe-path recipe.json

# 의존성 층은 Cargo.lock 이 바뀔 때만 다시 빌드된다
FROM chef AS builder
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked --bins

# 실행기. 시험한 claude 버전을 고정하고 스스로 갱신하지 않게 한다 (--target agent)
FROM node:22-bookworm-slim AS agent
RUN apt-get update \
  && apt-get install -y --no-install-recommends ca-certificates \
  && rm -rf /var/lib/apt/lists/* \
  && npm install -g @anthropic-ai/claude-code@2.1.332 \
  && npm cache clean --force
# docs/server-setup.sh 의 AGENT_UID 와 같은 번호
RUN groupmod -g 10001 node && usermod -u 10001 node
ENV DISABLE_AUTOUPDATER=1 CLAUDE_CONFIG_DIR=/claude HOME=/claude LC_ALL=C.UTF-8
WORKDIR /app
COPY --from=builder /app/target/release/donote-agent /app/donote-agent
COPY agent/rules.md /app/rules.md
USER node
EXPOSE 4448
ENTRYPOINT ["/app/donote-agent"]

FROM debian:bookworm-slim
RUN apt-get update \
  && apt-get install -y --no-install-recommends ca-certificates git openssh-client \
  && rm -rf /var/lib/apt/lists/*
ENV NODE_ENV=production
WORKDIR /app
# 스키마(schema.sql)는 바이너리에 들어 있어 런타임에 읽는 파일이 없다
COPY --from=builder /app/target/release/donote-backend /app/donote-backend
# 다른 곳에서 준비한 문서를 넣을 때 백엔드를 끄고 이 이미지로 돌린다
COPY --from=builder /app/target/release/donote-import /app/donote-import
EXPOSE 4446
ENTRYPOINT ["/app/donote-backend"]
