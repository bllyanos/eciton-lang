# One image has Tetramorium and builds the program, and another one only has the program.
FROM terium:0.0 AS build
COPY . .
RUN terium build . /app_name

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates tzdata && rm -rf /var/lib/apt/lists/*
COPY --from=build /app_name /usr/local/bin/app_name
USER 1000
ENTRYPOINT ["app_name"]
