# One file in a small image, as every program in Tetramorium can run.
ARG TERIUM=0.5
FROM terium:${TERIUM} AS build
COPY . .
RUN terium build . /soak

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates tzdata && rm -rf /var/lib/apt/lists/*
COPY --from=build /soak /usr/local/bin/soak
ENTRYPOINT ["soak"]
