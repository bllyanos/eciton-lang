# One image has Eciton and builds the program, and another one only has the program.
FROM eciton:0.0 AS build
COPY . .
RUN eciton build . /app_name

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates tzdata && rm -rf /var/lib/apt/lists/*
COPY --from=build /app_name /usr/local/bin/app_name
USER 1000
ENTRYPOINT ["app_name"]
