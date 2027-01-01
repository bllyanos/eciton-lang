# `ci/image.py --install` in the sources of Eciton makes the image `eciton:0.12`.
ARG ECITON=eciton:0.12
FROM ${ECITON} AS build
COPY . .
RUN eciton build . /server

FROM debian:trixie-slim
COPY --from=build /server /usr/local/bin/server
USER 1000
ENTRYPOINT ["server"]
