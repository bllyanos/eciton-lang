# From the root of the repository, with nothing in it that is not committed:
#   git archive HEAD | docker build -f site/Dockerfile --build-arg SWARM=swarm:0.4 -t swarm-site -
ARG SWARM=swarm:0.4
FROM ${SWARM} AS build
COPY . .
RUN swarm docs . site/pages && swarm build site /server

FROM debian:trixie-slim
COPY --from=build /server /usr/local/bin/server
USER 1000
EXPOSE 8791 8792
ENTRYPOINT ["server"]
