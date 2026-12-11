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
RUN cargo build --release --locked --bin donote-backend

FROM debian:bookworm-slim
RUN apt-get update \
  && apt-get install -y --no-install-recommends ca-certificates git openssh-client \
  && rm -rf /var/lib/apt/lists/*
ENV NODE_ENV=production
WORKDIR /app
# 스키마(schema.sql)는 바이너리에 들어 있어 런타임에 읽는 파일이 없다
COPY --from=builder /app/target/release/donote-backend /app/donote-backend
EXPOSE 4446
ENTRYPOINT ["/app/donote-backend"]
