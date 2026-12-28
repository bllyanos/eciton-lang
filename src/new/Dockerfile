# One image has Amerta and builds the program, and another one only has the program.
FROM amerta:0.0 AS build
COPY . .
RUN amerta build . /app_name

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates tzdata && rm -rf /var/lib/apt/lists/*
COPY --from=build /app_name /usr/local/bin/app_name
USER 1000
ENTRYPOINT ["app_name"]
