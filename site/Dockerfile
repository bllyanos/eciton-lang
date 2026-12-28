# From the root of the repository, with nothing in it that is not committed:
#   git archive HEAD | docker build -f site/Dockerfile --build-arg AMERTA=amerta:0.4 -t amerta-site -
ARG AMERTA=amerta:0.4
FROM ${AMERTA} AS build
COPY . .
RUN amerta docs . site/pages && amerta build site /server

FROM debian:trixie-slim
COPY --from=build /server /usr/local/bin/server
USER 1000
EXPOSE 8792
ENTRYPOINT ["server"]
