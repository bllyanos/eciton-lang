# One file in a small image, as every program in Amerta can run.
ARG AMERTA=0.5
FROM amerta:${AMERTA} AS build
COPY . .
RUN amerta build . /soak

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates tzdata && rm -rf /var/lib/apt/lists/*
COPY --from=build /soak /usr/local/bin/soak
ENTRYPOINT ["soak"]
