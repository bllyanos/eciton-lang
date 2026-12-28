# `ci/image.py --install` in the sources of Amerta makes the image `amerta:0.4`.
ARG AMERTA=amerta:0.4
FROM ${AMERTA} AS build
COPY . .
RUN amerta build . /server

FROM debian:trixie-slim
COPY --from=build /server /usr/local/bin/server
USER 1000
ENTRYPOINT ["server"]
