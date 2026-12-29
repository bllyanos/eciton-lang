# `ci/image.py --install` in the sources of Tetramorium makes the image `terium:0.7`.
ARG TERIUM=terium:0.7
FROM ${TERIUM} AS build
COPY . .
RUN terium build . /server

FROM debian:trixie-slim
COPY --from=build /server /usr/local/bin/server
USER 1000
ENTRYPOINT ["server"]
