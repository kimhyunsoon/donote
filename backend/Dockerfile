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

# Pensieve 뜻 찾기 모델(multilingual-e5-small 양자화 ONNX)과 ONNX Runtime. 받은 파일은 sha256 으로 확인한다
FROM debian:bookworm-slim AS model
RUN apt-get update \
  && apt-get install -y --no-install-recommends ca-certificates curl \
  && rm -rf /var/lib/apt/lists/*
WORKDIR /model
ARG HF=https://huggingface.co/Xenova/multilingual-e5-small/resolve/761b726dd34fb83930e26aab4e9ac3899aa1fa78
ARG ORT=https://github.com/microsoft/onnxruntime/releases/download/v1.32.0/onnxruntime-linux-x64-1.32.0.tgz
RUN curl -fsSL -o model.onnx "$HF/onnx/model_quantized.onnx" \
  && curl -fsSL -o tokenizer.json "$HF/tokenizer.json" \
  && curl -fsSL "$ORT" | tar xz --strip-components=2 onnxruntime-linux-x64-1.32.0/lib/libonnxruntime.so.1.32.0 \
  && mv libonnxruntime.so.1.32.0 libonnxruntime.so \
  && printf '%s  %s\n' \
    f80102d3f2a1229f387d3c81909990d8945513e347b0eab049f7de3c6f98c193 model.onnx \
    0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39 tokenizer.json \
    4213d6d8c42ac4754865849cb139d31fc39127db6a326babf90bbc81a6eb52fc libonnxruntime.so \
    | sha256sum -c - \
  && echo multilingual-e5-small-q > name

FROM debian:bookworm-slim
RUN apt-get update \
  && apt-get install -y --no-install-recommends ca-certificates git openssh-client \
  && rm -rf /var/lib/apt/lists/*
ENV NODE_ENV=production
WORKDIR /app
# 스키마(schema.sql)는 바이너리에 들어 있어 런타임에 읽는 파일이 없다
COPY --from=builder /app/target/release/donote-backend /app/donote-backend
COPY --from=model /model /app/model
EXPOSE 4446
ENTRYPOINT ["/app/donote-backend"]
