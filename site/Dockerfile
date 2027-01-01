# From the root of the repository, with nothing in it that is not committed:
#   git archive HEAD | docker build -f site/Dockerfile --build-arg ECITON=eciton:0.12 -t eciton-site -
ARG ECITON=eciton:0.12
FROM ${ECITON} AS build
COPY . .
RUN eciton docs . site/pages && cp -r install.sh site/media site/pages/ && eciton build site /server

FROM debian:trixie-slim
COPY --from=build /server /usr/local/bin/server
USER 1000
EXPOSE 8792
ENTRYPOINT ["server"]
