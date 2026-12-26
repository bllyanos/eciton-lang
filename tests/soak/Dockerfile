# One file in a small image, as every program in swarm can run.
FROM swarm:0.2 AS build
COPY . .
RUN swarm build . /soak

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates tzdata && rm -rf /var/lib/apt/lists/*
COPY --from=build /soak /usr/local/bin/soak
ENTRYPOINT ["soak"]
