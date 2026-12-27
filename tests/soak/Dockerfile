# One file in a small image, as every program in swarm can run.
ARG SWARM=0.3
FROM swarm:${SWARM} AS build
COPY . .
RUN swarm build . /soak

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates tzdata && rm -rf /var/lib/apt/lists/*
COPY --from=build /soak /usr/local/bin/soak
ENTRYPOINT ["soak"]
