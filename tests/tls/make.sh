#!/bin/sh
# Makes the certificates for the tests: two authorities, and a server at `localhost` that the first of
# them signed, twice, as if `next` came after `server`.
set -e
cd "$(dirname "$0")"
for who in ca other; do
  openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 36500 -subj "/CN=eciton test $who" \
    -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign" -keyout "$who.key" -out "$who.pem" 2>/dev/null
done
printf 'subjectAltName=DNS:localhost\nbasicConstraints=CA:FALSE\n' > server.ext
for who in server next; do
  openssl req -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -subj "/CN=localhost" -keyout "$who.key" -out "$who.csr" 2>/dev/null
  openssl x509 -req -in "$who.csr" -CA ca.pem -CAkey ca.key -days 36500 -extfile server.ext -out "$who.pem" 2>/dev/null
done
rm -f ca.key other.key ./*.csr server.ext ./*.srl
