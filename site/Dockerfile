# From the root of the repository, with nothing in it that is not committed:
#   git archive HEAD | docker build -f site/Dockerfile --build-arg TERIUM=terium:0.6 -t terium-site -
ARG TERIUM=terium:0.6
FROM ${TERIUM} AS build
COPY . .
RUN terium docs . site/pages && cp install.sh site/pages/ && terium build site /server

FROM debian:trixie-slim
COPY --from=build /server /usr/local/bin/server
USER 1000
EXPOSE 8792
ENTRYPOINT ["server"]
