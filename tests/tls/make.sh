#!/bin/sh
# Makes the certificates for the tests of `src/rt/client.rs`: two authorities, and a server
# at `localhost` that the first of them signed.
set -e
cd "$(dirname "$0")"
for who in ca other; do
  openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 36500 -subj "/CN=swarm test $who" \
    -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign" -keyout "$who.key" -out "$who.pem" 2>/dev/null
done
openssl req -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -subj "/CN=localhost" -keyout server.key -out server.csr 2>/dev/null
printf 'subjectAltName=DNS:localhost\nbasicConstraints=CA:FALSE\n' > server.ext
openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -days 36500 -extfile server.ext -out server.pem 2>/dev/null
rm -f ca.key other.key server.csr server.ext ./*.srl
