# One file in a small image, as every program in Eciton can run.
ARG ECITON=0.12
FROM eciton:${ECITON} AS build
COPY . .
RUN eciton build . /soak

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates tzdata && rm -rf /var/lib/apt/lists/*
COPY --from=build /soak /usr/local/bin/soak
ENTRYPOINT ["soak"]
