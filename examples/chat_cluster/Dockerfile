# `ci/image.py --install` in the sources of swarm makes the image `swarm:0.4`.
ARG SWARM=swarm:0.4
FROM ${SWARM} AS build
COPY . .
RUN swarm build . /server

FROM debian:trixie-slim
COPY --from=build /server /usr/local/bin/server
USER 1000
ENTRYPOINT ["server"]
